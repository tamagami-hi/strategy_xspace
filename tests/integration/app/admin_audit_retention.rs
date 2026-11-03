use crate::app::{ADMIN_EMAIL, ADMIN_PASSWORD, ADMIN_USERNAME, JOB_TICK, START, TestClock};
use crate::db::TestDatabase;
use sqlx::PgPool;
use ssp_app::Runtime;
use ssp_app::config::AppConfig;
use std::sync::Arc;
use time::{Duration, OffsetDateTime};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;

struct RetentionApp {
    clock: Arc<TestClock>,
    stop: oneshot::Sender<()>,
    server: JoinHandle<anyhow::Result<()>>,
}

fn config(database: &TestDatabase, data: &tempfile::TempDir, days: Option<&str>) -> AppConfig {
    AppConfig::from_lookup(|name| match name {
        "SSP_DATABASE_URL" => Some(database.url.clone()),
        "SSP_HTTP_ADDR" => Some("127.0.0.1:0".into()),
        "SSP_REQUIRE_ACCESS" => Some("false".into()),
        "SSP_DEV_ACCESS_EMAIL" => Some(ADMIN_EMAIL.into()),
        "SSP_HOME" | "SSP_APP_DATA_DIR" => Some(data.path().display().to_string()),
        "SSP_ADMIN_USERNAME" => Some(ADMIN_USERNAME.into()),
        "SSP_ADMIN_PASSWORD" => Some(ADMIN_PASSWORD.into()),
        "SSP_ADMIN_EMAIL" => Some(ADMIN_EMAIL.into()),
        "SSP_AUDIT_DAYS" => days.map(str::to_string),
        _ => None,
    })
    .unwrap()
}

impl RetentionApp {
    async fn start(config: AppConfig) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let clock = TestClock::at(START);
        let runtime = Runtime {
            clock: clock.clone(),
            job_tick: JOB_TICK,
        };
        let (stop, stopped) = oneshot::channel();
        let server = tokio::spawn(ssp_app::run_with(
            config,
            listener,
            async move {
                stopped.await.ok();
            },
            runtime,
        ));
        let client = reqwest::Client::new();
        for _ in 0..200 {
            if client
                .get(format!("http://{addr}/health"))
                .send()
                .await
                .is_ok()
            {
                return Self {
                    clock,
                    stop,
                    server,
                };
            }
            tokio::time::sleep(std::time::Duration::from_millis(25)).await;
        }
        stop.send(()).ok();
        let outcome = server.await;
        panic!("retention test server did not start: {outcome:?}");
    }

    async fn stop(self) {
        self.stop.send(()).unwrap();
        self.server.await.unwrap().unwrap();
    }
}

async fn append(pool: &PgPool, name: &str, at: OffsetDateTime) {
    sqlx::query(
        "insert into audit_events (at, action, target_id) values ($1, 'retention_fixture', $2)",
    )
    .bind(at)
    .bind(name)
    .execute(pool)
    .await
    .unwrap();
}

async fn names(pool: &PgPool) -> Vec<String> {
    sqlx::query_scalar(
        "select target_id from audit_events where action = 'retention_fixture' order by id",
    )
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn wait_for_names(pool: &PgPool, wanted: &[&str]) -> Vec<String> {
    for _ in 0..100 {
        let found = names(pool).await;
        if found == wanted {
            return found;
        }
        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
    }
    names(pool).await
}

async fn settle_ticks() {
    tokio::time::sleep(JOB_TICK * 3).await;
}

#[tokio::test]
async fn startup_prunes_only_rows_strictly_before_the_default_365_day_cutoff() {
    let (database, pool) = TestDatabase::migrated().await;
    let data = tempfile::tempdir().unwrap();
    let archive = data.path().join("archive.bin.zst");
    std::fs::write(&archive, b"an isolated archived fixture remains read-only").unwrap();
    let cutoff = START - Duration::days(365);
    append(&pool, "expired", cutoff - Duration::microseconds(1)).await;
    append(&pool, "boundary", cutoff).await;
    append(&pool, "newer", cutoff + Duration::microseconds(1)).await;
    append(&pool, "future", START + Duration::days(1)).await;
    sqlx::query(
        "insert into login_attempts (username, success, at) values ('old-attempt', false, $1)",
    )
    .bind(cutoff - Duration::days(1))
    .execute(&pool)
    .await
    .unwrap();
    let app = RetentionApp::start(config(&database, &data, None)).await;
    let kept = names(&pool).await;
    let attempts: i64 =
        sqlx::query_scalar("select count(*) from login_attempts where username = 'old-attempt'")
            .fetch_one(&pool)
            .await
            .unwrap();
    let archived = std::fs::read(&archive).unwrap();
    app.stop().await;
    database.drop(Some(pool)).await;
    assert_eq!(kept, ["boundary", "newer", "future"]);
    assert_eq!(attempts, 1);
    assert_eq!(archived, b"an isolated archived fixture remains read-only");
}

#[tokio::test]
async fn hourly_pruning_uses_the_injected_clock_never_runs_early_and_stops_on_shutdown() {
    let (database, pool) = TestDatabase::migrated().await;
    let data = tempfile::tempdir().unwrap();
    let app = RetentionApp::start(config(&database, &data, None)).await;
    let cutoff = START - Duration::days(365);
    append(
        &pool,
        "expired-after-start",
        cutoff - Duration::microseconds(1),
    )
    .await;
    append(&pool, "hour-boundary", cutoff + Duration::hours(1)).await;
    app.clock.advance(Duration::seconds(3599));
    settle_ticks().await;
    let before_hour = names(&pool).await;
    app.clock.advance(Duration::seconds(1));
    let first_hour = wait_for_names(&pool, &["hour-boundary"]).await;
    append(&pool, "expired-after-first-hour", cutoff).await;
    append(&pool, "second-hour-boundary", cutoff + Duration::hours(2)).await;
    app.clock.advance(Duration::seconds(3599));
    settle_ticks().await;
    let before_second_hour = names(&pool).await;
    app.clock.advance(Duration::seconds(1));
    let second_hour = wait_for_names(&pool, &["second-hour-boundary"]).await;
    let clock = app.clock.clone();
    app.stop().await;
    append(&pool, "expired-after-stop", cutoff).await;
    clock.advance(Duration::hours(1));
    settle_ticks().await;
    let stopped = names(&pool).await;
    database.drop(Some(pool)).await;
    assert_eq!(before_hour, ["expired-after-start", "hour-boundary"]);
    assert_eq!(first_hour, ["hour-boundary"]);
    assert_eq!(
        before_second_hour,
        [
            "hour-boundary",
            "expired-after-first-hour",
            "second-hour-boundary"
        ]
    );
    assert_eq!(second_hour, ["second-hour-boundary"]);
    assert_eq!(stopped, ["second-hour-boundary", "expired-after-stop"]);
}

#[tokio::test]
async fn configured_audit_days_are_used_both_at_startup_and_the_next_hour() {
    let (database, pool) = TestDatabase::migrated().await;
    let data = tempfile::tempdir().unwrap();
    let cutoff = START - Duration::days(2);
    append(&pool, "expired", cutoff - Duration::microseconds(1)).await;
    append(&pool, "boundary", cutoff).await;
    append(&pool, "next-hour-boundary", cutoff + Duration::hours(1)).await;
    let app = RetentionApp::start(config(&database, &data, Some("2"))).await;
    let at_start = names(&pool).await;
    app.clock.advance(Duration::hours(1));
    let at_hour = wait_for_names(&pool, &["next-hour-boundary"]).await;
    app.stop().await;
    database.drop(Some(pool)).await;
    assert_eq!(at_start, ["boundary", "next-hour-boundary"]);
    assert_eq!(at_hour, ["next-hour-boundary"]);
}

#[tokio::test]
async fn startup_refuses_to_serve_if_the_required_pruning_fails() {
    let (database, pool) = TestDatabase::migrated().await;
    let data = tempfile::tempdir().unwrap();
    append(&pool, "expired", START - Duration::days(366)).await;
    sqlx::raw_sql(
        "create function refuse_pruning() returns trigger language plpgsql as $$ begin \
        raise exception 'test pruning failure'; end $$; create trigger refuse_pruning \
        before delete on audit_events for each row execute function refuse_pruning()",
    )
    .execute(&pool)
    .await
    .unwrap();
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let runtime = Runtime {
        clock: TestClock::at(START),
        job_tick: JOB_TICK,
    };
    let outcome = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        ssp_app::run_with(
            config(&database, &data, None),
            listener,
            std::future::pending(),
            runtime,
        ),
    )
    .await;
    let kept = names(&pool).await;
    database.drop(Some(pool)).await;
    assert!(
        matches!(outcome, Ok(Err(_))),
        "startup must refuse failed retention: {outcome:?}"
    );
    assert_eq!(kept, ["expired"]);
}

#[tokio::test]
async fn hourly_pruning_retries_a_failed_delete_next_hour_rather_than_every_tick() {
    let (database, pool) = TestDatabase::migrated().await;
    let data = tempfile::tempdir().unwrap();
    let app = RetentionApp::start(config(&database, &data, None)).await;
    append(&pool, "expired", START - Duration::days(366)).await;
    sqlx::raw_sql(
        "create sequence pruning_attempts; create function refuse_pruning() returns trigger \
         language plpgsql as $$ begin perform nextval('pruning_attempts'); \
         raise exception 'test pruning failure'; end $$; create trigger refuse_pruning \
         before delete on audit_events for each row execute function refuse_pruning()",
    )
    .execute(&pool)
    .await
    .unwrap();
    app.clock.advance(Duration::hours(1));
    settle_ticks().await;
    let first_attempt: (i64, bool) =
        sqlx::query_as("select last_value, is_called from pruning_attempts")
            .fetch_one(&pool)
            .await
            .unwrap();
    let retained = names(&pool).await;
    app.clock.advance(Duration::seconds(3599));
    settle_ticks().await;
    let before_retry: (i64, bool) =
        sqlx::query_as("select last_value, is_called from pruning_attempts")
            .fetch_one(&pool)
            .await
            .unwrap();
    sqlx::query("drop trigger refuse_pruning on audit_events")
        .execute(&pool)
        .await
        .unwrap();
    app.clock.advance(Duration::seconds(1));
    let retried = wait_for_names(&pool, &[]).await;
    app.stop().await;
    database.drop(Some(pool)).await;
    assert_eq!(first_attempt, (1, true));
    assert_eq!(retained, ["expired"]);
    assert_eq!(before_retry, (1, true));
    assert!(
        retried.is_empty(),
        "retention must retry next hour: {retried:?}"
    );
}
