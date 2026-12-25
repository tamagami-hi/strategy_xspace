use crate::app::{Reply, START, TestApp};
use crate::archive::{archive_copy, copy_tree, fixtures};
use axum::Router;
use axum::http::StatusCode;
use axum::routing::get;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::jobs::lot_refresh;
use ssp_app::jobs::queue::{self, Kind};
use std::time::Duration as Wait;
use tempfile::TempDir;
use time::macros::{date, datetime};
use time::{Date, Duration, OffsetDateTime};
use tokio::net::TcpListener;

mod kept;
mod retry;
mod seeded;

pub const FILE: &str = include_str!("../../fixtures/lot_master/api-scrip-master-detailed.csv");
pub const FRIDAY_NINE: OffsetDateTime = datetime!(2026-10-30 09:00:00 +05:30);
pub const FRIDAY_EVENING: OffsetDateTime = datetime!(2026-10-30 18:00:00 +05:30);
pub const FRIDAY_MORNING: OffsetDateTime = datetime!(2026-10-30 11:00:00 +05:30);
pub const SEEDED_LOTS: i64 = 22;

pub async fn served(status: StatusCode, body: &'static str) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let app = Router::new().route("/master.csv", get(move || async move { (status, body) }));
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });
    format!("http://{address}/master.csv")
}

pub fn lot_archive() -> TempDir {
    let root = archive_copy();
    let sensex = fixtures().join("../sensex/INDICES/SENSEX");
    copy_tree(&sensex, &root.path().join("INDICES/SENSEX"));
    for folder in ["INDICES_FnO", "STOCKS"] {
        let matrix = fixtures().join("../matrix").join(folder);
        copy_tree(&matrix, &root.path().join(folder));
    }
    root
}

pub async fn app_at(at: OffsetDateTime, url: &str) -> TestApp {
    let archive = fixtures();
    let root = archive.to_str().unwrap();
    let changes = [
        ("SSP_ARCHIVE_DIR", Some(root)),
        ("SSP_LOT_MASTER_URL", Some(url)),
    ];
    TestApp::start_at(at, &changes).await
}

pub async fn held_app_at(at: OffsetDateTime, url: &str) -> TestApp {
    let archive = fixtures();
    let root = archive.to_str().unwrap();
    let changes = [
        ("SSP_ARCHIVE_DIR", Some(root)),
        ("SSP_LOT_MASTER_URL", Some(url)),
    ];
    TestApp::start_held(at, &changes).await
}

pub async fn jobs_of(app: &TestApp) -> Vec<(Value, String, Option<String>)> {
    sqlx::query_as(
        "select target, status, error from jobs where kind = 'lot_refresh' order by created_at",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

pub async fn once_ended(app: &TestApp, jobs: usize) -> (Value, String, Option<String>) {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(20);
    loop {
        let found = jobs_of(app).await;
        let ended = |row: &(Value, String, Option<String>)| row.1 == "done" || row.1 == "failed";
        if found.len() == jobs && found.iter().all(ended) {
            return found.last().unwrap().clone();
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the refresh did not end: {found:?}"
        );
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
}

pub async fn dhan_lots(app: &TestApp) -> i64 {
    sqlx::query_scalar("select count(*) from lot_days where source = 'dhan'")
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

pub async fn lots(app: &TestApp) -> i64 {
    sqlx::query_scalar("select count(*) from lot_sizes")
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

type Refreshed = (String, String, i32, Date, String, bool, bool);

pub async fn refreshed_rows(app: &TestApp) -> Vec<Refreshed> {
    sqlx::query_as(
        "select underlying, instrument_kind, lot_size, first_expiry, source, verified, \
         verified_at is not null from lot_sizes where source like '%api-scrip-master%' \
         order by instrument_kind, underlying, first_expiry",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

pub async fn audited(app: &TestApp, action: &str) -> Vec<Value> {
    sqlx::query_scalar("select detail from audit_events where action = $1 order by id")
        .bind(action)
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

pub fn no_file_left(app: &TestApp) {
    let left = app.data_path().join("tmp/lot-master.csv");
    assert!(!left.exists(), "{} stayed", left.display());
}

pub async fn reminders(app: &TestApp) -> Value {
    let admin = app.admin().await;
    let me: Reply = app.call(Method::GET, "/api/v1/auth/me", &admin, None).await;
    me.body["reminders"].clone()
}

pub fn row(underlying: &str, kind: &str, lot: i32, from: Date) -> Refreshed {
    let source = "dhan api-scrip-master-detailed.csv 2026-10-30".to_string();
    let (underlying, kind) = (underlying.to_string(), kind.to_string());
    (underlying, kind, lot, from, source, true, true)
}

#[tokio::test]
async fn at_nine_only_the_held_lots_that_differ_are_added_naming_the_file_s_date() {
    let url = served(StatusCode::OK, FILE).await;
    let archive = lot_archive();
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.path().to_str()),
        ("SSP_LOT_MASTER_URL", Some(url.as_str())),
    ];
    let app = TestApp::start_at(FRIDAY_NINE, &changes).await;
    let (target, status, error) = once_ended(&app, 1).await;
    assert_eq!((status.as_str(), error), ("done", None));
    assert_eq!(target, json!({"after_close": "2026-10-30"}));
    let on_the_day = date!(2026 - 10 - 30);
    assert_eq!(
        refreshed_rows(&app).await,
        [
            row("RELIANCE", "equity", 1, on_the_day),
            row("SENSEX", "index_option", 20, date!(2027 - 02 - 25)),
            row("RELIANCE", "stock_future", 500, date!(2026 - 11 - 24)),
            row("RELIANCE", "stock_future", 250, date!(2027 - 01 - 26)),
        ]
    );
    let events = audited(&app, "lot_refresh").await;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0]["added"], 4);
    assert_eq!(events[0]["file_date"], "2026-10-30");
    assert_eq!(events[0]["lots"], 9);
    no_file_left(&app);
    app.stop().await;
}

#[tokio::test]
async fn the_same_file_the_next_market_day_adds_nothing() {
    let url = served(StatusCode::OK, FILE).await;
    let app = app_at(FRIDAY_NINE, &url).await;
    once_ended(&app, 1).await;
    let before = lots(&app).await;
    app.clock.advance(Duration::days(3));
    let (target, status, _) = once_ended(&app, 2).await;
    assert_eq!(
        (target["after_close"].as_str(), status.as_str()),
        (Some("2026-11-02"), "done")
    );
    assert_eq!(lots(&app).await, before);
    assert_eq!(audited(&app, "lot_refresh").await[1]["added"], 0);
    app.stop().await;
}

#[tokio::test]
async fn a_failed_download_changes_nothing_and_tells_the_admin() {
    let url = served(StatusCode::SERVICE_UNAVAILABLE, "try later").await;
    let app = app_at(FRIDAY_NINE, &url).await;
    let (_, status, error) = once_ended(&app, 1).await;
    assert_eq!(status, "failed");
    assert!(error.as_deref().unwrap().contains("503"), "{error:?}");
    assert_eq!(lots(&app).await, SEEDED_LOTS);
    assert_eq!(audited(&app, "lot_refresh_failed").await.len(), 1);
    let reminders = reminders(&app).await;
    let reminder = reminders
        .as_array()
        .unwrap()
        .iter()
        .find(|reminder| reminder["kind"] == "lot_refresh_failed")
        .unwrap_or_else(|| panic!("no reminder: {reminders}"));
    assert!(reminder["error"].as_str().unwrap().contains("503"));
    no_file_left(&app);
    app.stop().await;
}

#[tokio::test]
async fn a_malformed_file_changes_nothing_names_its_line_and_is_deleted() {
    let body: &'static str = Box::leak(
        format!("{FILE}NSE,D,5,NA,FUTSTK,1594,INFY,x,y,FUT,NA,12.5,2026-11-24,0,XX,1\n")
            .into_boxed_str(),
    );
    let url = served(StatusCode::OK, body).await;
    let app = app_at(FRIDAY_NINE, &url).await;
    let (_, status, error) = once_ended(&app, 1).await;
    assert_eq!(status, "failed");
    assert!(error.as_deref().unwrap().contains("INFY"), "{error:?}");
    assert_eq!(lots(&app).await, SEEDED_LOTS);
    no_file_left(&app);
    app.stop().await;
}

#[tokio::test]
async fn a_later_success_ends_the_admin_s_reminder() {
    let url = served(StatusCode::OK, "EXCH_ID\nNSE\n").await;
    let app = app_at(FRIDAY_NINE, &url).await;
    once_ended(&app, 1).await;
    sqlx::query("update jobs set status = 'done', error = null where kind = 'lot_refresh'")
        .execute(&app.pool)
        .await
        .unwrap();
    let kinds = reminders(&app).await;
    assert!(!kinds.to_string().contains("lot_refresh_failed"), "{kinds}");
    app.stop().await;
}

#[tokio::test]
async fn the_download_waits_for_nine_and_is_queued_once() {
    let url = served(StatusCode::OK, FILE).await;
    let app = app_at(FRIDAY_NINE - Duration::hours(1), &url).await;
    tokio::time::sleep(Wait::from_millis(200)).await;
    assert_eq!(jobs_of(&app).await.len(), 0);
    app.clock.advance(Duration::hours(1));
    once_ended(&app, 1).await;
    tokio::time::sleep(Wait::from_millis(200)).await;
    assert_eq!(jobs_of(&app).await.len(), 1);
    app.stop().await;
}

#[tokio::test]
async fn after_the_close_a_day_not_yet_downloaded_is_downloaded() {
    let url = served(StatusCode::OK, FILE).await;
    let app = app_at(FRIDAY_EVENING, &url).await;
    let (target, status, _) = once_ended(&app, 1).await;
    assert_eq!(target, json!({"after_close": "2026-10-30"}));
    assert_eq!(status, "done");
    app.stop().await;
}

#[tokio::test]
async fn a_day_is_downloaded_once_even_across_a_restart() {
    let url = served(StatusCode::OK, FILE).await;
    let app = app_at(FRIDAY_NINE - Duration::hours(1), &url).await;
    for _ in 0..2 {
        lot_refresh::queue_for_day(&app.pool, date!(2026 - 10 - 29), app.clock.now())
            .await
            .unwrap();
    }
    assert_eq!(jobs_of(&app).await.len(), 1);
    app.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_a_queued_refresh_stays_held_through_the_session() {
    let url = served(StatusCode::OK, FILE).await;
    let app = held_app_at(FRIDAY_MORNING, &url).await;
    let mut connection = app.pool.acquire().await.unwrap();
    let target = json!({"after_close": "2026-10-29"});
    let now = app.clock.now();
    queue::enqueue(&mut connection, None, Kind::LotRefresh, &target, now)
        .await
        .unwrap();
    drop(connection);
    tokio::time::sleep(Wait::from_millis(200)).await;
    let jobs = jobs_of(&app).await;
    assert!(jobs.iter().all(|job| job.1 == "queued"), "{jobs:?}");
    assert_eq!(lots(&app).await, SEEDED_LOTS);
    app.stop().await;
}

#[tokio::test]
async fn a_weekend_or_a_holiday_queues_no_download() {
    let url = served(StatusCode::OK, FILE).await;
    let app = app_at(START, &url).await;
    for exchange in ["NSE", "BSE"] {
        sqlx::query(
            "insert into exchange_holidays (date, exchange, description, source, entered_by, \
             entered_at) select '2026-11-02', $1, 'a day off', 'the test', id, now() \
             from users where role = 'admin'",
        )
        .bind(exchange)
        .execute(&app.pool)
        .await
        .unwrap();
    }
    tokio::time::sleep(Wait::from_millis(200)).await;
    assert_eq!(jobs_of(&app).await.len(), 0);
    app.clock
        .advance(Duration::hours(39) + Duration::minutes(30));
    tokio::time::sleep(Wait::from_millis(200)).await;
    assert_eq!(jobs_of(&app).await.len(), 0);
    app.clock.advance(Duration::days(1));
    let (target, _, _) = once_ended(&app, 1).await;
    assert_eq!(target, json!({"after_close": "2026-11-03"}));
    app.stop().await;
}

#[tokio::test]
async fn without_a_url_there_is_no_refresh() {
    let archive = fixtures();
    let changes = [("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap()))];
    let app = TestApp::start_at(FRIDAY_NINE, &changes).await;
    tokio::time::sleep(Wait::from_millis(200)).await;
    assert_eq!(jobs_of(&app).await.len(), 0);
    app.stop().await;
}

#[tokio::test]
async fn a_refresh_rebuilds_the_catalogue_from_the_rows_as_they_stand() {
    let url = served(StatusCode::OK, FILE).await;
    let app = app_at(START, &url).await;
    let admin = app.admin().await;
    let deadline = tokio::time::Instant::now() + Wait::from_secs(10);
    while queue::has_pending(&app.pool, Kind::MarketScan)
        .await
        .unwrap()
    {
        assert!(tokio::time::Instant::now() < deadline, "market_scan ran on");
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
    sqlx::query("delete from lot_sizes where underlying = 'NIFTY'")
        .execute(&app.pool)
        .await
        .unwrap();
    let path = "/api/v1/market/underlyings";
    let before = app.call(Method::GET, path, &admin, None).await;
    let stands_in = r#""stand_ins":{"lot_sizes":[{""#;
    assert!(!before.text.contains(stands_in), "{}", before.text);
    app.clock.advance(Duration::hours(39));
    once_ended(&app, 1).await;
    let after = app.call(Method::GET, path, &admin, None).await;
    assert!(after.text.contains(stands_in), "{}", after.text);
    assert!(!after.text.contains("no_lot_size"), "{}", after.text);
    app.stop().await;
}
