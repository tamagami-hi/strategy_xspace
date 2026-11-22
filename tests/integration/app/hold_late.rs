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

fn late_runner(harness: &Harness) -> Runner {
    Runner {
        pool: harness.pool.clone(),
        clock: Arc::new(FirstReadASecondEarly {
            reads: AtomicUsize::new(0),
            then: harness.clock.clone(),
        }),
        worker: "late-runner".to_string(),
        handlers: HashMap::from([(Kind::BuilderRun, forever(harness.started.clone()))]),
        tick: TICK,
        archive: None,
        data: None,
    }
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

#[tokio::test]
async fn a_tick_that_read_the_clock_before_the_open_claims_nothing_more_once_it_sees_the_hold() {
    let harness = harness(datetime!(2026-10-30 09:15 +05:30), forever).await;
    sqlx::query("update settings set value = '9' where key = any($1)")
        .bind(["max_builder_jobs", "max_jobs_per_user"].as_slice())
        .execute(&harness.pool)
        .await
        .unwrap();
    let jobs = [harness.enqueue().await, harness.enqueue().await];
    harness.stays(jobs[0], "queued").await;
    let late = tokio::spawn(late_runner(&harness).run());
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while ever_claimed(&harness.pool).await == 0 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "nothing was claimed"
        );
        tokio::time::sleep(Wait::from_millis(10)).await;
    }
    for job in jobs {
        harness.wait_for(job, "queued").await;
        harness.stays(job, "queued").await;
    }
    late.abort();
    let _ = late.await;
    assert_eq!(ever_claimed(&harness.pool).await, 1);
    assert_eq!(harness.started.load(Ordering::SeqCst), 0);
    harness.stop().await;
}

#[tokio::test]
async fn a_job_claimed_by_a_tick_that_read_the_clock_before_the_open_goes_back_unstarted() {
    let harness = harness(datetime!(2026-10-30 09:15 +05:30), forever).await;
    let job = harness.enqueue().await;
    harness.stays(job, "queued").await;
    let late = tokio::spawn(late_runner(&harness).run());
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while !claimed_once(&harness.pool, job).await {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the late runner never claimed the job"
        );
        tokio::time::sleep(Wait::from_millis(10)).await;
    }
    harness.wait_for(job, "queued").await;
    harness.stays(job, "queued").await;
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
