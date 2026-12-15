use super::*;

async fn claimed_once(pool: &PgPool, job: Uuid) -> bool {
    sqlx::query_scalar("select started_at is not null from jobs where id = $1")
        .bind(job)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn ever_claimed(pool: &PgPool) -> i64 {
    sqlx::query_scalar("select count(*) from jobs where started_at is not null")
        .fetch_one(pool)
        .await
        .unwrap()
}

fn late_runner(harness: &Harness) -> (Runner, Arc<FirstReadASecondEarly>) {
    let clock = Arc::new(FirstReadASecondEarly {
        reads: AtomicUsize::new(0),
        then: harness.clock.clone(),
    });
    let runner = Runner {
        pool: harness.pool.clone(),
        clock: clock.clone(),
        worker: "late-runner".to_string(),
        handlers: HashMap::from([(Kind::BuilderRun, forever(harness.started.clone()))]),
        tick: TICK,
        archive: None,
        data: None,
        span_configured: false,
        rates: None,
        candles: None,
        gauge: Arc::new(Readings::default()),
    };
    (runner, clock)
}

struct FirstReadASecondEarly {
    reads: AtomicUsize,
    then: Arc<TestClock>,
}

impl Clock for FirstReadASecondEarly {
    fn now(&self) -> OffsetDateTime {
        match self.reads.fetch_add(1, Ordering::SeqCst) {
            0 => self.then.now() - Duration::seconds(1),
            _ => self.then.now(),
        }
    }
}

const LATE_TICK_READS: usize = 6;

async fn ticked_late(harness: &Harness) -> JoinHandle<()> {
    let (runner, clock) = late_runner(harness);
    let late = tokio::spawn(runner.run());
    until_counted_at_least(
        &clock.reads,
        LATE_TICK_READS,
        "the late runner never ticked",
    )
    .await;
    late
}

async fn until_counted_at_least(counter: &AtomicUsize, count: usize, what: &str) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while counter.load(Ordering::SeqCst) < count {
        assert!(tokio::time::Instant::now() < deadline, "{what}");
        tokio::time::sleep(Wait::from_millis(10)).await;
    }
}

#[tokio::test]
async fn with_the_hold_on_a_tick_that_read_the_clock_before_the_open_claims_nothing_once_it_sees_the_hold()
 {
    let harness = harness(datetime!(2026-10-30 09:15 +05:30), forever).await;
    switch_hold(&harness.pool, true).await;
    sqlx::query("update settings set value = '9' where key = any($1)")
        .bind(["max_builder_jobs", "max_jobs_per_user"].as_slice())
        .execute(&harness.pool)
        .await
        .unwrap();
    let jobs = [harness.enqueue().await, harness.enqueue().await];
    harness.stays(jobs[0], "queued").await;
    let late = ticked_late(&harness).await;
    for job in jobs {
        harness.stays(job, "queued").await;
    }
    late.abort();
    let _ = late.await;
    assert_eq!(ever_claimed(&harness.pool).await, 0);
    assert_eq!(harness.started.load(Ordering::SeqCst), 0);
    harness.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_a_tick_that_read_the_clock_before_the_open_never_takes_the_job_and_it_runs_at_the_close()
 {
    let harness = harness(datetime!(2026-10-30 09:15 +05:30), forever).await;
    switch_hold(&harness.pool, true).await;
    let job = harness.enqueue().await;
    harness.stays(job, "queued").await;
    let late = ticked_late(&harness).await;
    harness.stays(job, "queued").await;
    assert!(!claimed_once(&harness.pool, job).await);
    assert_eq!(harness.started.load(Ordering::SeqCst), 0);
    assert_eq!(harness.counts(job).await, (0, 0));
    late.abort();
    let _ = late.await;
    harness
        .clock
        .advance(Duration::hours(6) + Duration::minutes(25));
    harness.wait_for(job, "running").await;
    harness.stop().await;
}
