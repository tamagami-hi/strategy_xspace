use crate::app::TestClock;
use crate::db::TestDatabase;
use serde_json::json;
use sqlx::PgPool;
use ssp_app::config::DEFAULT_LIMITS;
use ssp_app::db::settings::seed_limits;
use ssp_app::jobs::queue::{self, Kind};
use ssp_app::jobs::room::Readings;
use ssp_app::jobs::runner::{Handler, Outcome, Runner, StopOnDrop};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration as Wait;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const TICK: Wait = Wait::from_millis(20);
const PATIENCE: Wait = Wait::from_secs(10);

async fn stopped(
    runner: tokio::task::JoinHandle<()>,
    connection: sqlx::pool::PoolConnection<sqlx::Postgres>,
    database: TestDatabase,
    pool: PgPool,
) {
    runner.abort();
    let _ = runner.await;
    drop(connection);
    database.drop(Some(pool)).await;
}

async fn owner_and_analysis(pool: &PgPool) -> (Uuid, Uuid) {
    let owner = Uuid::now_v7();
    sqlx::query(
        "insert into users (id, username, email, role, password_hash, must_change_password, \
         active) values ($1, 'ann', 'ann@example.com', 'user', 'x', false, true)",
    )
    .bind(owner)
    .execute(pool)
    .await
    .unwrap();
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into analyses (id, owner_id, subject_kind, subject_ids, kind, automatic, \
         parameters, seed, status, output_path, created_at) values ($1, $2, 'run', \
         array[$1], 'attribution', false, '{}', 1, 'queued', 'x', now())",
    )
    .bind(id)
    .bind(owner)
    .execute(pool)
    .await
    .unwrap();
    (owner, id)
}

fn until_stopped(running: Arc<AtomicUsize>) -> Handler {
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

async fn reading_began(running: &AtomicUsize) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    while running.load(Ordering::SeqCst) != 1 {
        assert!(
            tokio::time::Instant::now() < deadline,
            "the read never began"
        );
        tokio::time::sleep(TICK).await;
    }
}

async fn status_is(pool: &PgPool, id: Uuid, want: &str) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let status: String = sqlx::query_scalar("select status from analyses where id = $1")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap();
        if status == want {
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the analysis is {status}"
        );
        tokio::time::sleep(TICK).await;
    }
}

async fn read_runner(
    at: OffsetDateTime,
) -> (
    TestDatabase,
    PgPool,
    Arc<TestClock>,
    Arc<AtomicUsize>,
    tokio::task::JoinHandle<()>,
) {
    let (database, pool) = TestDatabase::migrated().await;
    seed_limits(&pool, &DEFAULT_LIMITS).await.unwrap();
    let clock = TestClock::at(at);
    let running = Arc::new(AtomicUsize::new(0));
    let runner = Runner {
        pool: pool.clone(),
        clock: clock.clone(),
        worker: "test-runner".to_string(),
        handlers: HashMap::from([(Kind::MarketRead, until_stopped(running.clone()))]),
        tick: TICK,
        archive: None,
        data: None,
        span_configured: false,
        rates: None,
        candles: None,
        gauge: Arc::new(Readings::default()),
    };
    let handle = tokio::spawn(runner.run());
    (database, pool, clock, running, handle)
}

#[tokio::test]
async fn with_the_hold_on_at_the_open_a_running_read_goes_back_to_the_queue_with_its_analysis() {
    let friday_before_open = datetime!(2026-10-30 09:14 +05:30);
    let (database, pool, clock, running, runner) = read_runner(friday_before_open).await;
    crate::hold::switch_hold(&pool, true).await;
    let (owner, id) = owner_and_analysis(&pool).await;
    let mut connection = pool.acquire().await.unwrap();
    let target = json!({ "analysis_id": id });
    let row = queue::enqueue(
        &mut connection,
        Some(owner),
        Kind::MarketRead,
        &target,
        clock.now_at(Duration::ZERO),
    )
    .await
    .unwrap();
    status_is(&pool, id, "running").await;
    reading_began(&running).await;
    clock.advance(Duration::minutes(1));
    status_is(&pool, id, "queued").await;
    let reason: Option<String> = sqlx::query_scalar("select last_reason from jobs where id = $1")
        .bind(row.id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(reason.as_deref(), Some("requeued_at_open"));
    stopped(runner, connection, database, pool).await;
}

#[tokio::test]
async fn a_cancel_while_it_reads_ends_the_analysis() {
    let (database, pool, clock, _, runner) = read_runner(datetime!(2026-10-31 18:00 +05:30)).await;
    let (owner, id) = owner_and_analysis(&pool).await;
    let mut connection = pool.acquire().await.unwrap();
    let target = json!({ "analysis_id": id });
    let row = queue::enqueue(
        &mut connection,
        Some(owner),
        Kind::MarketRead,
        &target,
        clock.now_at(Duration::ZERO),
    )
    .await
    .unwrap();
    status_is(&pool, id, "running").await;
    sqlx::query("update jobs set cancel_requested = true where id = $1")
        .bind(row.id)
        .execute(&pool)
        .await
        .unwrap();
    status_is(&pool, id, "cancelled").await;
    stopped(runner, connection, database, pool).await;
}

async fn second_owner(pool: &PgPool) -> Uuid {
    let owner = Uuid::now_v7();
    sqlx::query(
        "insert into users (id, username, email, role, password_hash, must_change_password, \
         active) values ($1, 'bea', 'bea@example.com', 'user', 'x', false, true)",
    )
    .bind(owner)
    .execute(pool)
    .await
    .unwrap();
    owner
}

async fn limit(pool: &PgPool, key: &str, value: i64) {
    sqlx::query("update settings set value = to_jsonb($2::int) where key = $1")
        .bind(key)
        .bind(value as i32)
        .execute(pool)
        .await
        .unwrap();
}

#[tokio::test]
async fn it_counts_against_the_builder_slots_and_each_user_s_own() {
    let (database, pool) = TestDatabase::migrated().await;
    seed_limits(&pool, &DEFAULT_LIMITS).await.unwrap();
    let (ann, id) = owner_and_analysis(&pool).await;
    let bea = second_owner(&pool).await;
    limit(&pool, "max_builder_jobs", 1).await;
    limit(&pool, "max_jobs_per_user", 5).await;
    let now = datetime!(2026-10-31 18:00 +05:30);
    let mut connection = pool.acquire().await.unwrap();
    let target = json!({ "analysis_id": id });
    let read = Kind::MarketRead;
    queue::enqueue(&mut connection, Some(ann), read, &target, now)
        .await
        .unwrap();
    let run = json!({ "run_id": Uuid::now_v7() });
    let builder = Kind::BuilderRun;
    queue::enqueue(&mut connection, Some(ann), builder, &run, now)
        .await
        .unwrap();
    queue::enqueue(&mut connection, Some(bea), builder, &run, now)
        .await
        .unwrap();
    let kinds = [read, builder];
    let first = queue::claim(&pool, &kinds, "one", now).await.unwrap();
    assert_eq!(first.unwrap().kind, "market_read");
    assert_eq!(queue::claim(&pool, &kinds, "two", now).await.unwrap(), None);
    limit(&pool, "max_builder_jobs", 5).await;
    limit(&pool, "max_jobs_per_user", 1).await;
    let next = queue::claim(&pool, &kinds, "two", now).await.unwrap();
    let owner: Uuid = sqlx::query_scalar("select owner_id from jobs where id = $1")
        .bind(next.unwrap().id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(owner, bea);
    assert_eq!(
        queue::claim(&pool, &kinds, "three", now).await.unwrap(),
        None
    );
    drop(connection);
    database.drop(Some(pool)).await;
}
