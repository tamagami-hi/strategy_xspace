use crate::app::{START, TestClock};
use crate::queue::{queue_db, user};
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_app::clock::Clock;
use ssp_app::config::DEFAULT_LIMITS;
use ssp_app::db::runs::{self, NewRun};
use ssp_app::jobs::analysis;
use ssp_app::jobs::queue::{self, Kind};
use ssp_app::jobs::room::Readings;
use ssp_app::jobs::runner::Runner;
use std::collections::HashMap;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration as Wait;
use time::Duration;
use time::macros::date;
use uuid::Uuid;

async fn run_and_its_job(pool: &PgPool, owner: Uuid) -> (Uuid, Uuid) {
    let strategy = Uuid::now_v7();
    sqlx::query(
        "insert into strategies (id, owner_id, name, latest_version, archived) \
         values ($1, $2, 'straddle', 1, false)",
    )
    .bind(strategy)
    .bind(owner)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into strategy_versions (strategy_id, version, owner_id, created_by, spec, \
         schema_version) values ($1, 1, $2, $2, '{}', 1)",
    )
    .bind(strategy)
    .bind(owner)
    .execute(pool)
    .await
    .unwrap();
    let new = NewRun {
        owner,
        strategy_id: strategy,
        strategy_version: 1,
        name: "October",
        date_from: date!(2026 - 10 - 01),
        date_to: date!(2026 - 10 - 29),
        data_mode: "per_second",
        bar_timeframe: None,
        fill_model: "next_touch",
        fill_delay_seconds: None,
        capital_paise: None,
        benchmark_sharpe: None,
        brokerage_plan_id: None,
        include_untrusted_days: false,
        special_sessions: "include",
        candles: None,
        holdout_spent: false,
    };
    let mut connection = pool.acquire().await.unwrap();
    let run = runs::insert(&mut connection, &new, START).await.unwrap();
    let target = json!({ "run_id": run });
    let job = queue::enqueue(
        &mut connection,
        Some(owner),
        Kind::BuilderRun,
        &target,
        START,
    )
    .await
    .unwrap();
    (run, job.id)
}

async fn run_state(pool: &PgPool, run: Uuid) -> (String, Option<String>, bool) {
    sqlx::query_as("select status, error, finished_at is not null from runs where id = $1")
        .bind(run)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn once_not_running(pool: &PgPool, run: Uuid) -> (String, Option<String>, bool) {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(5);
    loop {
        let state = run_state(pool, run).await;
        if state.0 != "running" || tokio::time::Instant::now() >= deadline {
            return state;
        }
        tokio::time::sleep(Wait::from_millis(10)).await;
    }
}

async fn analysis_state(pool: &PgPool, analysis: Uuid) -> (String, Option<Value>, bool) {
    sqlx::query_as("select status, summary, finished_at is not null from analyses where id = $1")
        .bind(analysis)
        .fetch_one(pool)
        .await
        .unwrap()
}

async fn once_released(pool: &PgPool, analysis: Uuid) -> (String, Option<Value>, bool) {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(5);
    loop {
        let state = analysis_state(pool, analysis).await;
        if state.0 != "running" || tokio::time::Instant::now() >= deadline {
            return state;
        }
        tokio::time::sleep(Wait::from_millis(10)).await;
    }
}

#[tokio::test]
async fn an_analysis_whose_job_lapses_is_queued_again_and_fails_with_its_job() {
    let (database, pool) = queue_db(DEFAULT_LIMITS).await;
    ssp_app::db::settings::seed_admin_settings(&pool, 1, 5_000)
        .await
        .unwrap();
    let owner = user(&pool, "ann").await;
    let (run, _) = run_and_its_job(&pool, owner).await;
    let mut connection = pool.acquire().await.unwrap();
    let base = format!("users/{owner}/runs/{run}/analysis/base");
    let (analysis, job) = analysis::queue_full(&mut connection, run, None, &base, START)
        .await
        .unwrap()
        .unwrap();
    drop(connection);
    let clock = TestClock::at(START);
    let runner = Runner {
        pool: pool.clone(),
        clock: clock.clone(),
        worker: "ssp-app:stayed".to_string(),
        handlers: HashMap::new(),
        tick: Wait::from_millis(20),
        archive: None,
        data: None,
        span_configured: false,
        rates: None,
        candles: None,
        gauge: Arc::new(Readings::default()),
    };
    let ticking = tokio::spawn(runner.run());
    for attempt in 1..=3 {
        let claimed = queue::claim(&pool, &[Kind::Analysis], "ssp-worker:lost", clock.now())
            .await
            .unwrap();
        assert_eq!(claimed.map(|row| row.id), Some(job), "attempt {attempt}");
        let mut transaction = pool.begin().await.unwrap();
        assert!(
            queue::mark_running(&mut *transaction, job, "ssp-worker:lost")
                .await
                .unwrap()
        );
        sqlx::query("update analyses set status = 'running' where id = $1")
            .bind(analysis)
            .execute(&mut *transaction)
            .await
            .unwrap();
        transaction.commit().await.unwrap();
        clock.advance(Duration::seconds(61));
        let lapsed = json!({ "error": "its lease lapsed on each of 3 attempts" });
        let want = match attempt {
            3 => ("failed".to_string(), Some(lapsed), true),
            _ => ("queued".to_string(), None, false),
        };
        assert_eq!(
            once_released(&pool, analysis).await,
            want,
            "attempt {attempt}"
        );
    }
    ticking.abort();
    let _ = ticking.await;
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_run_whose_job_lapses_is_queued_again_and_fails_with_its_job() {
    let (database, pool) = queue_db(DEFAULT_LIMITS).await;
    let owner = user(&pool, "ann").await;
    let (run, job) = run_and_its_job(&pool, owner).await;
    let clock = TestClock::at(START);
    let runner = Runner {
        pool: pool.clone(),
        clock: clock.clone(),
        worker: "the-runner-that-stayed".to_string(),
        handlers: HashMap::new(),
        tick: Wait::from_millis(20),
        archive: None,
        data: None,
        span_configured: false,
        rates: None,
        candles: None,
        gauge: Arc::new(Readings::default()),
    };
    let ticking = tokio::spawn(runner.run());
    for attempt in 1..=3 {
        let now = clock.now();
        let claimed = queue::claim(&pool, &[Kind::BuilderRun], "lost", now)
            .await
            .unwrap();
        assert_eq!(claimed.map(|row| row.id), Some(job), "attempt {attempt}");
        let mut transaction = pool.begin().await.unwrap();
        assert!(
            queue::mark_running(&mut *transaction, job, "lost")
                .await
                .unwrap()
        );
        runs::mark_running(&mut transaction, run, now)
            .await
            .unwrap();
        transaction.commit().await.unwrap();
        clock.advance(Duration::seconds(61));
        let want = match attempt {
            3 => (
                "failed",
                Some("its lease lapsed on each of 3 attempts"),
                true,
            ),
            _ => ("queued", None, false),
        };
        let (status, error, finished) = once_not_running(&pool, run).await;
        assert_eq!(
            (status.as_str(), error.as_deref(), finished),
            want,
            "attempt {attempt}"
        );
    }
    ticking.abort();
    let _ = ticking.await;
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_run_asked_to_stop_whose_job_lapses_ends_cancelled_with_its_job() {
    let (database, pool) = queue_db(DEFAULT_LIMITS).await;
    let owner = user(&pool, "ann").await;
    let (run, job) = run_and_its_job(&pool, owner).await;
    let clock = TestClock::at(START);
    let runner = Runner {
        pool: pool.clone(),
        clock: clock.clone(),
        worker: "the-runner-that-stayed".to_string(),
        handlers: HashMap::new(),
        tick: Wait::from_millis(20),
        archive: None,
        data: None,
        span_configured: false,
        rates: None,
        candles: None,
        gauge: Arc::new(Readings::default()),
    };
    let ticking = tokio::spawn(runner.run());
    let now = clock.now();
    let claimed = queue::claim(&pool, &[Kind::BuilderRun], "lost", now)
        .await
        .unwrap();
    assert_eq!(claimed.map(|row| row.id), Some(job));
    let mut transaction = pool.begin().await.unwrap();
    assert!(
        queue::mark_running(&mut *transaction, job, "lost")
            .await
            .unwrap()
    );
    runs::mark_running(&mut transaction, run, now)
        .await
        .unwrap();
    sqlx::query("update jobs set cancel_requested = true where id = $1")
        .bind(job)
        .execute(&mut *transaction)
        .await
        .unwrap();
    transaction.commit().await.unwrap();
    clock.advance(Duration::seconds(61));
    let (status, error, finished) = once_not_running(&pool, run).await;
    assert_eq!(
        (status.as_str(), error.as_deref(), finished),
        ("cancelled", None, true)
    );
    let ended = queue::by_id(&pool, job).await.unwrap().unwrap();
    assert_eq!((ended.status.as_str(), ended.error), ("cancelled", None));
    ticking.abort();
    let _ = ticking.await;
    database.drop(Some(pool)).await;
}

async fn bytes_after_lapsing(data: Option<&Path>, folder: &Path) -> (String, Option<i64>) {
    let (database, pool) = queue_db(DEFAULT_LIMITS).await;
    ssp_app::db::settings::seed_admin_settings(&pool, 1, 5_000)
        .await
        .unwrap();
    let owner = user(&pool, "ann").await;
    let (run, _) = run_and_its_job(&pool, owner).await;
    let mut connection = pool.acquire().await.unwrap();
    let output = folder.file_name().unwrap().to_str().unwrap();
    let (analysis, job) = analysis::queue_full(&mut connection, run, None, output, START)
        .await
        .unwrap()
        .unwrap();
    drop(connection);
    sqlx::query("update jobs set max_attempts = 1 where id = $1")
        .bind(job)
        .execute(&pool)
        .await
        .unwrap();
    let clock = TestClock::at(START);
    let runner = Runner {
        pool: pool.clone(),
        clock: clock.clone(),
        worker: "ssp-app:stayed".to_string(),
        handlers: HashMap::new(),
        tick: Wait::from_millis(20),
        archive: None,
        data: data.map(Path::to_path_buf),
        span_configured: false,
        rates: None,
        candles: None,
        gauge: Arc::new(Readings::default()),
    };
    let ticking = tokio::spawn(runner.run());
    let claimed = queue::claim(&pool, &[Kind::Analysis], "ssp-worker:lost", clock.now())
        .await
        .unwrap();
    assert_eq!(claimed.map(|row| row.id), Some(job));
    sqlx::query("update analyses set status = 'running' where id = $1")
        .bind(analysis)
        .execute(&pool)
        .await
        .unwrap();
    clock.advance(Duration::seconds(61));
    assert_eq!(once_released(&pool, analysis).await.0, "failed");
    ticking.abort();
    let _ = ticking.await;
    let recorded = sqlx::query_as("select status, results_bytes from analyses where id = $1")
        .bind(analysis)
        .fetch_one(&pool)
        .await
        .unwrap();
    database.drop(Some(pool)).await;
    recorded
}

#[tokio::test]
async fn an_analysis_failed_by_its_lease_records_what_its_folder_holds_but_its_view() {
    let data = tempfile::tempdir().unwrap();
    let folder = data.path().join("base");
    std::fs::create_dir_all(folder.join("view")).unwrap();
    std::fs::write(folder.join("view/daily.parquet"), "already on the run").unwrap();
    std::fs::write(folder.join("job.json"), "seven b").unwrap();
    assert_eq!(
        bytes_after_lapsing(Some(data.path()), &folder).await,
        ("failed".to_string(), Some(7))
    );
}

#[tokio::test]
async fn an_analysis_failed_by_its_lease_stays_unknown_without_a_data_folder() {
    let data = tempfile::tempdir().unwrap();
    assert_eq!(
        bytes_after_lapsing(None, &data.path().join("base")).await,
        ("failed".to_string(), None)
    );
}
