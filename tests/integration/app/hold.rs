use crate::app::TestClock;
use crate::db::TestDatabase;
use serde_json::json;
use sqlx::PgPool;
use ssp_app::clock::Clock;
use ssp_app::config::DEFAULT_LIMITS;
use ssp_app::db::settings::seed_limits;
use ssp_app::jobs::queue::{self, JobRow, Kind};
use ssp_app::jobs::room::Readings;
use ssp_app::jobs::runner::{Handler, Outcome, Runner, StopOnDrop};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration as Wait;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use tokio::task::JoinHandle;
use uuid::Uuid;

const TICK: Wait = Wait::from_millis(20);
const PATIENCE: Wait = Wait::from_secs(5);
const FRIDAY_10: OffsetDateTime = datetime!(2026-10-30 10:00 +05:30);

pub async fn switch_hold(pool: &PgPool, on: bool) {
    sqlx::query(
        "insert into settings (key, value) values ('market_hours_hold', $1) \
         on conflict (key) do update set value = excluded.value",
    )
    .bind(json!(on))
    .execute(pool)
    .await
    .unwrap();
}

struct Harness {
    database: TestDatabase,
    pool: PgPool,
    clock: Arc<TestClock>,
    owner: Uuid,
    started: Arc<AtomicUsize>,
    runner: JoinHandle<()>,
}

fn forever(started: Arc<AtomicUsize>) -> Handler {
    Arc::new(move |_job| {
        let started = started.clone();
        Box::pin(async move {
            started.fetch_add(1, Ordering::SeqCst);
            std::future::pending::<Outcome>().await
        })
    })
}

fn blocking_until_stopped(running: Arc<AtomicUsize>) -> Handler {
    Arc::new(move |_job| {
        let running = running.clone();
        Box::pin(async move {
            let stop = Arc::new(AtomicBool::new(false));
            let _stop_on_drop = StopOnDrop(stop.clone());
            let work = tokio::task::spawn_blocking(move || {
                running.fetch_add(1, Ordering::SeqCst);
                let given_up = std::time::Instant::now() + PATIENCE * 2;
                while !stop.load(Ordering::SeqCst) && std::time::Instant::now() < given_up {
                    std::thread::sleep(Wait::from_millis(5));
                }
                running.fetch_sub(1, Ordering::SeqCst);
            });
            let _ = work.await;
            Outcome::Done(None)
        })
    })
}

async fn until_counted(counter: &AtomicUsize, count: usize, what: &str) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while counter.load(Ordering::SeqCst) != count {
        assert!(tokio::time::Instant::now() < deadline, "{what}");
        tokio::time::sleep(Wait::from_millis(10)).await;
    }
}

fn at_once(started: Arc<AtomicUsize>, outcome: Outcome) -> Handler {
    Arc::new(move |_job| {
        let (started, outcome) = (started.clone(), outcome.clone());
        Box::pin(async move {
            started.fetch_add(1, Ordering::SeqCst);
            outcome
        })
    })
}

fn requeued_when_told(started: Arc<AtomicUsize>) -> Handler {
    Arc::new(move |_job| {
        let started = started.clone();
        Box::pin(async move {
            started.fetch_add(1, Ordering::SeqCst);
            until_counted(
                &started,
                2,
                "the test never told the handler to give its job back",
            )
            .await;
            Outcome::Requeue("awaiting_registration".to_string())
        })
    })
}

fn done(started: Arc<AtomicUsize>) -> Handler {
    at_once(started, Outcome::Done(Some(json!({"ran": true}))))
}

fn failing(started: Arc<AtomicUsize>) -> Handler {
    at_once(started, Outcome::Failed("the fixture refused".to_string()))
}

async fn harness(at: OffsetDateTime, handler: fn(Arc<AtomicUsize>) -> Handler) -> Harness {
    let (database, pool) = TestDatabase::migrated().await;
    seed_limits(&pool, &DEFAULT_LIMITS).await.unwrap();
    let owner = Uuid::now_v7();
    sqlx::query(
        "insert into users (id, username, email, role, password_hash, must_change_password, \
         active) values ($1, 'ann', 'ann@example.com', 'user', 'x', false, true)",
    )
    .bind(owner)
    .execute(&pool)
    .await
    .unwrap();
    let clock = TestClock::at(at);
    let started = Arc::new(AtomicUsize::new(0));
    let runner = Runner {
        pool: pool.clone(),
        clock: clock.clone(),
        worker: "test-runner".to_string(),
        handlers: HashMap::from([(Kind::BuilderRun, handler(started.clone()))]),
        tick: TICK,
        archive: None,
        data: None,
        span_configured: false,
        rates: None,
        candles: None,
        gauge: Arc::new(Readings::default()),
    };
    Harness {
        database,
        runner: tokio::spawn(runner.run()),
        pool,
        clock,
        owner,
        started,
    }
}

impl Harness {
    async fn enqueue(&self) -> Uuid {
        let mut connection = self.pool.acquire().await.unwrap();
        let now = self.clock.now();
        queue::enqueue(
            &mut connection,
            Some(self.owner),
            Kind::BuilderRun,
            &json!({}),
            now,
        )
        .await
        .unwrap()
        .id
    }

    async fn job(&self, id: Uuid) -> JobRow {
        queue::by_id(&self.pool, id).await.unwrap().unwrap()
    }

    async fn counts(&self, id: Uuid) -> (i32, i32) {
        sqlx::query_as("select attempts, requeues from jobs where id = $1")
            .bind(id)
            .fetch_one(&self.pool)
            .await
            .unwrap()
    }

    async fn wait_for(&self, id: Uuid, status: &str) -> JobRow {
        let deadline = tokio::time::Instant::now() + PATIENCE;
        loop {
            let row = self.job(id).await;
            if row.status == status {
                return row;
            }
            assert!(
                tokio::time::Instant::now() < deadline,
                "still {} after {PATIENCE:?}, not {status}",
                row.status
            );
            tokio::time::sleep(Wait::from_millis(10)).await;
        }
    }

    async fn stays(&self, id: Uuid, status: &str) {
        tokio::time::sleep(TICK * 15).await;
        assert_eq!(self.job(id).await.status, status);
    }

    async fn ask_to_stop(&self, id: Uuid) {
        sqlx::query("update jobs set cancel_requested = true where id = $1")
            .bind(id)
            .execute(&self.pool)
            .await
            .unwrap();
    }

    async fn holiday(&self, exchange: &str) {
        sqlx::query(
            "insert into exchange_holidays (date, exchange, description, source, entered_by, \
             entered_at) values ('2026-10-30', $1, 'test', 'test', $2, now())",
        )
        .bind(exchange)
        .bind(self.owner)
        .execute(&self.pool)
        .await
        .unwrap();
    }

    async fn stop(self) {
        self.runner.abort();
        let _ = self.runner.await;
        self.database.drop(Some(self.pool)).await;
    }
}

#[tokio::test]
async fn with_the_hold_on_inside_the_session_a_run_waits_and_starts_at_the_close() {
    let harness = harness(FRIDAY_10, done).await;
    switch_hold(&harness.pool, true).await;
    let job = harness.enqueue().await;
    harness.stays(job, "queued").await;
    assert_eq!(harness.started.load(Ordering::SeqCst), 0);
    harness
        .clock
        .advance(Duration::hours(5) + Duration::minutes(40));
    let finished = harness.wait_for(job, "done").await;
    assert_eq!(
        finished.progress.map(|progress| progress.0),
        Some(json!({"ran": true}))
    );
    assert_eq!(harness.started.load(Ordering::SeqCst), 1);
    harness.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_a_holiday_on_one_exchange_still_holds_and_on_both_releases_the_hold() {
    let harness = harness(FRIDAY_10, done).await;
    switch_hold(&harness.pool, true).await;
    let job = harness.enqueue().await;
    harness.holiday("NSE").await;
    harness.stays(job, "queued").await;
    harness.holiday("BSE").await;
    harness.wait_for(job, "done").await;
    harness.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_a_run_running_at_the_open_is_requeued_with_no_attempt_counted() {
    let harness = harness(datetime!(2026-10-30 09:14 +05:30), forever).await;
    switch_hold(&harness.pool, true).await;
    let job = harness.enqueue().await;
    harness.wait_for(job, "running").await;
    harness.clock.advance(Duration::minutes(1));
    let requeued = harness.wait_for(job, "queued").await;
    assert_eq!(requeued.last_reason.as_deref(), Some("requeued_at_open"));
    assert_eq!(harness.counts(job).await, (0, 1));
    harness.stays(job, "queued").await;
    assert_eq!(harness.started.load(Ordering::SeqCst), 1);
    harness
        .clock
        .advance(Duration::hours(6) + Duration::minutes(25));
    harness.wait_for(job, "running").await;
    let deadline = tokio::time::Instant::now() + Wait::from_secs(5);
    while harness.started.load(Ordering::SeqCst) < 2 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the handler did not start again"
        );
        tokio::time::sleep(Wait::from_millis(10)).await;
    }
    assert_eq!(harness.started.load(Ordering::SeqCst), 2);
    harness.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_blocking_work_running_at_the_open_is_told_to_stop_and_ends() {
    let harness = harness(datetime!(2026-10-30 09:14 +05:30), blocking_until_stopped).await;
    switch_hold(&harness.pool, true).await;
    let job = harness.enqueue().await;
    harness.wait_for(job, "running").await;
    let running = &harness.started;
    until_counted(running, 1, "the blocking work never started").await;
    harness.clock.advance(Duration::minutes(1));
    let requeued = harness.wait_for(job, "queued").await;
    assert_eq!(requeued.last_reason.as_deref(), Some("requeued_at_open"));
    until_counted(running, 0, "the blocking work kept running after the open").await;
    harness.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_a_weekday_with_no_fo_row_in_force_holds_work_all_day() {
    let harness = harness(datetime!(2026-10-30 20:00 +05:30), done).await;
    switch_hold(&harness.pool, true).await;
    sqlx::query("delete from market_sessions where exchange = 'BSE' and segment = 'fo'")
        .execute(&harness.pool)
        .await
        .unwrap();
    let job = harness.enqueue().await;
    harness.stays(job, "queued").await;
    harness.clock.advance(Duration::days(1));
    harness.wait_for(job, "done").await;
    harness.stop().await;
}

#[tokio::test]
async fn a_cancel_reaches_a_running_job_within_a_second() {
    let harness = harness(datetime!(2026-10-31 11:00 +05:30), forever).await;
    let job = harness.enqueue().await;
    harness.wait_for(job, "running").await;
    sqlx::query("update jobs set cancel_requested = true where id = $1")
        .bind(job)
        .execute(&harness.pool)
        .await
        .unwrap();
    let asked = tokio::time::Instant::now();
    harness.wait_for(job, "cancelled").await;
    assert!(
        asked.elapsed() < Wait::from_secs(1),
        "{:?}",
        asked.elapsed()
    );
    harness.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_a_running_job_asked_to_stop_as_the_session_opens_ends_cancelled_not_queued()
 {
    let harness = harness(datetime!(2026-10-30 09:14 +05:30), forever).await;
    switch_hold(&harness.pool, true).await;
    let job = harness.enqueue().await;
    harness.wait_for(job, "running").await;
    harness.ask_to_stop(job).await;
    harness.clock.advance(Duration::minutes(1));
    harness.wait_for(job, "cancelled").await;
    assert_eq!(harness.counts(job).await, (0, 0));
    harness.stop().await;
}

#[tokio::test]
async fn a_job_asked_to_stop_that_its_handler_gives_back_ends_cancelled_not_queued() {
    let harness = harness(datetime!(2026-10-31 11:00 +05:30), requeued_when_told).await;
    let job = harness.enqueue().await;
    until_counted(&harness.started, 1, "the handler never started").await;
    harness.ask_to_stop(job).await;
    harness.started.store(2, Ordering::SeqCst);
    harness.wait_for(job, "cancelled").await;
    harness.stays(job, "cancelled").await;
    assert_eq!(harness.started.load(Ordering::SeqCst), 2);
    harness.stop().await;
}

#[tokio::test]
async fn a_failing_handler_fails_its_job_with_the_error() {
    let harness = harness(datetime!(2026-10-31 11:00 +05:30), failing).await;
    let job = harness.enqueue().await;
    let failed = harness.wait_for(job, "failed").await;
    assert_eq!(failed.error.as_deref(), Some("the fixture refused"));
    harness.stop().await;
}

#[tokio::test]
async fn a_running_job_renews_its_lease_so_it_never_lapses() {
    let harness = harness(datetime!(2026-10-31 11:00 +05:30), forever).await;
    let job = harness.enqueue().await;
    harness.wait_for(job, "running").await;
    for _ in 0..4 {
        harness.clock.advance(Duration::seconds(30));
        tokio::time::sleep(TICK * 4).await;
    }
    harness.stays(job, "running").await;
    assert_eq!(harness.counts(job).await, (0, 0));
    assert_eq!(harness.started.load(Ordering::SeqCst), 1);
    harness.stop().await;
}

#[path = "hold_late.rs"]
mod late;
#[path = "hold_switch.rs"]
mod switch;
