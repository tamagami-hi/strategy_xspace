use crate::app::TestApp;
use crate::archive::fixtures;
use crate::db::TestDatabase;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::jobs::queue::{self, Kind};
use std::path::{Path, PathBuf};
use std::time::Duration as Wait;
use tempfile::TempDir;
use time::macros::{date, datetime};
use time::{Date, Duration, OffsetDateTime};

pub const FRIDAY_MORNING: OffsetDateTime = datetime!(2026-10-30 11:00:00 +05:30);
pub const FRIDAY_EVENING: OffsetDateTime = datetime!(2026-10-30 18:00:00 +05:30);
const FRIDAY_BEFORE_THE_OPEN: OffsetDateTime = datetime!(2026-10-30 08:00:00 +05:30);
const SATURDAY_MORNING: OffsetDateTime = datetime!(2026-10-31 10:01:00 +05:30);

pub fn rates_case(case: &str) -> TempDir {
    let from = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/rates")
        .join(case);
    let folder = tempfile::tempdir().unwrap();
    for file in ["changes.json", "observations.jsonl"] {
        std::fs::copy(from.join(file), folder.path().join(file)).unwrap();
    }
    folder
}

pub async fn rates_app(at: OffsetDateTime, rates: &Path) -> TestApp {
    let archive: PathBuf = fixtures();
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.to_str()),
        ("SSP_RATES_DIR", rates.to_str()),
    ];
    TestApp::start_at(at, &changes).await
}

pub type Job = (Value, String, Option<String>, Option<Value>);

pub async fn imports(app: &TestApp) -> Vec<Job> {
    sqlx::query_as(
        "select target, status, error, progress from jobs where kind = 'rate_import' \
         order by created_at",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

pub async fn once_ended(app: &TestApp, jobs: usize) -> Job {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(20);
    loop {
        let found = imports(app).await;
        let ended = |job: &Job| job.1 == "done" || job.1 == "failed";
        if found.len() == jobs && found.iter().all(ended) {
            return found.last().unwrap().clone();
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the import did not end: {found:?}"
        );
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
}

pub type Rate = (Date, i64, String, bool);

pub async fn rates(app: &TestApp) -> Vec<Rate> {
    sqlx::query_as(
        "select effective_from, rate_ppb, source, entered_by is not null from risk_free_rates \
         order by effective_from",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

pub async fn admin_rate(app: &TestApp, effective_from: Date, rate_ppb: i64) {
    sqlx::query(
        "insert into risk_free_rates (effective_from, rate_ppb, entered_by, entered_at, note) \
         select $1, $2, id, now(), 'by hand' from users where username = 'admin'",
    )
    .bind(effective_from)
    .bind(rate_ppb)
    .execute(&app.pool)
    .await
    .unwrap();
}

pub async fn audited(app: &TestApp, action: &str) -> Vec<(Option<String>, Value)> {
    sqlx::query_as("select target_id, detail from audit_events where action = $1 order by id")
        .bind(action)
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

async fn rewrites(app: &TestApp) -> Vec<Value> {
    sqlx::query_scalar(
        "select target from jobs where kind = 'market_scan' and target ? 'market_days' \
         order by created_at",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

const R525: i64 = 52_500_000;
const R550: i64 = 55_000_000;
const R575: i64 = 57_500_000;

#[tokio::test]
async fn after_the_close_a_forward_change_is_entered_audited_and_rewritten() {
    let folder = rates_case("forward");
    let app = rates_app(FRIDAY_MORNING, folder.path()).await;
    admin_rate(&app, date!(2025 - 12 - 05), R525).await;
    tokio::time::sleep(Wait::from_millis(400)).await;
    assert!(imports(&app).await.is_empty(), "no import before the close");
    app.clock.advance(Duration::hours(7));
    let (target, status, error, summary) = once_ended(&app, 1).await;
    assert_eq!((status.as_str(), error), ("done", None));
    assert_eq!(target.get("asked_by"), None);
    assert_eq!(target["sha256"]["changes"].as_str().map(str::len), Some(64));
    let wanted: Vec<Rate> = vec![
        (date!(2025 - 12 - 05), R525, "admin".to_string(), true),
        (date!(2026 - 10 - 07), R550, "rbi_import".to_string(), false),
    ];
    assert_eq!(rates(&app).await, wanted);
    let events = audited(&app, "risk_free_rate_imported").await;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].1["effective_from"], "2026-10-07");
    let summary = summary.unwrap();
    assert_eq!(summary["entered"][0]["effective_from"], "2026-10-07");
    assert_eq!(summary["newest_observation"]["week_ended"], "2026-11-27");
    assert!(
        summary["files"]["changes"]
            .as_str()
            .unwrap()
            .contains("mpc_decision")
    );
    let span = json!({ "market_days": { "from": "2026-10-07", "to": null } });
    assert_eq!(rewrites(&app).await, [span]);
    app.stop().await;
}

#[tokio::test]
async fn an_admins_row_on_the_same_date_is_never_changed() {
    let folder = rates_case("same_date");
    let app = rates_app(FRIDAY_MORNING, folder.path()).await;
    admin_rate(&app, date!(2025 - 12 - 05), R525).await;
    admin_rate(&app, date!(2026 - 10 - 07), R575).await;
    let before = rates(&app).await;
    app.clock.advance(Duration::hours(7));
    let (_, status, _, summary) = once_ended(&app, 1).await;
    assert_eq!(status, "done");
    assert_eq!(rates(&app).await, before);
    assert_eq!(
        summary.unwrap()["plan"]["disagreements"][0]["kind"],
        "same_date"
    );
    assert!(audited(&app, "risk_free_rate_imported").await.is_empty());
    assert!(rewrites(&app).await.is_empty());
    app.stop().await;
}

#[tokio::test]
async fn a_refused_folder_enters_nothing_and_says_so() {
    let folder = rates_case("torn");
    let app = rates_app(FRIDAY_EVENING, folder.path()).await;
    let (_, status, error, _) = once_ended(&app, 1).await;
    assert_eq!(status, "failed");
    assert!(error.unwrap().contains("observations.jsonl line 2"));
    assert!(rates(&app).await.is_empty());
    let failed = audited(&app, "rate_import_failed").await;
    assert_eq!(failed.len(), 1);
    assert!(failed[0].1["error"].as_str().unwrap().contains("torn"));
    app.stop().await;
}

fn mended(folder: &Path) {
    let observations = folder.join("observations.jsonl");
    let text = std::fs::read_to_string(&observations).unwrap();
    std::fs::write(&observations, format!("{}\n", text.lines().next().unwrap())).unwrap();
}

async fn minutes_pass(app: &TestApp, minutes: usize) {
    for _ in 0..minutes {
        app.clock.advance(Duration::minutes(1));
        tokio::time::sleep(Wait::from_millis(500)).await;
    }
}

#[tokio::test]
async fn the_same_files_are_read_once_and_changed_ones_within_a_minute() {
    let folder = rates_case("torn");
    let app = rates_app(FRIDAY_EVENING, folder.path()).await;
    once_ended(&app, 1).await;
    minutes_pass(&app, 3).await;
    assert_eq!(imports(&app).await.len(), 1, "a refused folder, unchanged");
    mended(folder.path());
    minutes_pass(&app, 1).await;
    let (_, status, _, _) = once_ended(&app, 2).await;
    assert_eq!(status, "done", "the same evening");
    app.clock.advance(Duration::days(3));
    minutes_pass(&app, 2).await;
    assert_eq!(
        imports(&app).await.len(),
        2,
        "unchanged after Monday's close"
    );
    app.stop().await;
}

#[tokio::test]
async fn files_fetched_on_a_saturday_are_read_that_morning() {
    let folder = rates_case("forward");
    let app = rates_app(SATURDAY_MORNING, folder.path()).await;
    let (_, status, error, _) = once_ended(&app, 1).await;
    assert_eq!((status.as_str(), error), ("done", None));
    assert_eq!(rates(&app).await.len(), 1);
    app.stop().await;
}

#[tokio::test]
async fn files_changed_before_the_open_are_read_and_those_of_the_session_after_the_close() {
    let folder = rates_case("torn");
    let app = rates_app(FRIDAY_BEFORE_THE_OPEN, folder.path()).await;
    once_ended(&app, 1).await;
    app.clock.advance(Duration::hours(3));
    mended(folder.path());
    minutes_pass(&app, 2).await;
    assert_eq!(
        imports(&app).await.len(),
        1,
        "none while the session is open"
    );
    app.clock.advance(Duration::hours(7));
    let (_, status, _, _) = once_ended(&app, 2).await;
    assert_eq!(status, "done");
    app.stop().await;
}

#[tokio::test]
async fn an_import_asked_for_in_the_session_waits_for_the_close() {
    let folder = rates_case("forward");
    let app = rates_app(FRIDAY_MORNING, folder.path()).await;
    let mut connection = app.pool.acquire().await.unwrap();
    let now = app.clock.now();
    queue::enqueue(&mut connection, None, Kind::RateImport, &json!({}), now)
        .await
        .unwrap();
    drop(connection);
    tokio::time::sleep(Wait::from_millis(600)).await;
    assert_eq!(imports(&app).await[0].1, "queued");
    app.clock.advance(Duration::hours(7));
    let (_, status, _, _) = once_ended(&app, 1).await;
    assert_eq!(status, "done");
    app.stop().await;
}

#[tokio::test]
async fn a_rate_import_is_claimed_only_while_no_other_system_job_runs() {
    let (database, pool) = TestDatabase::migrated().await;
    let at = datetime!(2026-12-08 18:00 +05:30);
    let mut connection = pool.acquire().await.unwrap();
    let rewrite = json!({});
    let busy = queue::enqueue(&mut connection, None, Kind::MarketScan, &rewrite, at)
        .await
        .unwrap();
    queue::enqueue(&mut connection, None, Kind::RateImport, &json!({}), at)
        .await
        .unwrap();
    drop(connection);
    sqlx::query("update jobs set status = 'running' where id = $1")
        .bind(busy.id)
        .execute(&pool)
        .await
        .unwrap();
    let kinds = [Kind::RateImport];
    assert_eq!(queue::claim(&pool, &kinds, "w", at).await.unwrap(), None);
    sqlx::query("update jobs set status = 'done' where id = $1")
        .bind(busy.id)
        .execute(&pool)
        .await
        .unwrap();
    let claimed = queue::claim(&pool, &kinds, "w", at).await.unwrap().unwrap();
    assert_eq!(claimed.kind, "rate_import");
    let other = [Kind::MarketScan];
    queue::enqueue(
        &mut pool.acquire().await.unwrap(),
        None,
        Kind::MarketScan,
        &rewrite,
        at,
    )
    .await
    .unwrap();
    assert_eq!(
        queue::claim(&pool, &other, "w", at).await.unwrap(),
        None,
        "the import runs alone"
    );
    database.drop(Some(pool)).await;
}
