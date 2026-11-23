use crate::app::TestApp;
use crate::archive::fixtures;
use crate::builder::{ended, examples, start};
use crate::limits::support::{Ready, ready};
use crate::runs::{post_run, run_body, strategy_of};
use crate::store_jobs::{ask, dates, settled, storage, transcodes};
use crate::sweeps::{SWEEPS, grid_body};
use crate::walk_forward::{body as walk_body, finished};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

const FRIDAY_10: OffsetDateTime = datetime!(2026-10-30 10:00 +05:30);
const MONDAY_10: OffsetDateTime = datetime!(2026-11-02 10:00 +05:30);
const STATUS: &str = "/api/v1/market/status";
const HOLD: &str = "/api/v1/admin/settings/market_hours_hold";

fn ms(at: OffsetDateTime) -> i64 {
    at.unix_timestamp() * 1000
}

fn in_the_session(ready: &Ready) {
    let app = &ready.work.app;
    app.clock.advance(MONDAY_10 - app.clock.now());
}

async fn swept(ready: &Ready, path: &str, body: Value) -> Uuid {
    let work = &ready.work;
    let reply = work
        .app
        .call(Method::POST, path, &work.owner, Some(body))
        .await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    assert_eq!(reply.body["starts_after_ts"], Value::Null, "{}", reply.text);
    reply.body["sweep_id"].as_str().unwrap().parse().unwrap()
}

#[tokio::test]
async fn with_the_hold_off_a_run_posted_inside_the_session_starts_at_once_and_finishes() {
    let app = start(FRIDAY_10, &examples()).await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, "straddle", "NIFTY").await;
    let reply = post_run(&app, &admin, run_body(strategy, "2026-10-26", "2026-10-28")).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    assert_eq!(reply.body["starts_after_ts"], Value::Null, "{}", reply.text);
    let run: Uuid = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    assert!(app.clock.now() < datetime!(2026-10-30 15:40 +05:30));
    app.stop().await;
}

#[tokio::test]
async fn with_the_hold_off_a_sweep_posted_inside_the_session_runs_to_its_end() {
    let ready = ready().await;
    in_the_session(&ready);
    let id = swept(&ready, SWEEPS, grid_body(ready.work.strategy)).await;
    finished(&ready, id).await;
    ready.work.app.stop().await;
}

#[tokio::test]
async fn with_the_hold_off_a_walk_forward_posted_inside_the_session_runs_to_its_end() {
    let ready = ready().await;
    in_the_session(&ready);
    let walk = format!("{SWEEPS}/walk-forward");
    let id = swept(&ready, &walk, walk_body(ready.work.strategy)).await;
    finished(&ready, id).await;
    ready.work.app.stop().await;
}

#[tokio::test]
async fn with_the_hold_off_a_transcode_asked_inside_the_session_builds_its_days() {
    let cache = tempfile::tempdir().unwrap();
    let archive = fixtures();
    let changes = [
        ("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap())),
        ("SSP_CACHE_DIR", Some(cache.path().to_str().unwrap())),
        ("SSP_CACHE_BUDGET_GIB", Some("1")),
    ];
    let app = TestApp::start_at(FRIDAY_10, &changes).await;
    let admin = app.admin().await;
    settled(&app).await;
    let asked = ask(&app, &admin, "2026-09-01", "2026-10-29").await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    settled(&app).await;
    let found = transcodes(&app).await;
    assert!(
        found.iter().all(|(_, status, _)| status == "done"),
        "{found:?}"
    );
    let stored = dates(&storage(&app, &admin).await);
    assert!(stored.contains(&"2026-10-29".to_string()), "{stored:?}");
    app.stop().await;
}

#[tokio::test]
async fn the_market_status_says_the_session_is_open_and_whether_the_hold_is_on() {
    let app = TestApp::start_at(FRIDAY_10, &[]).await;
    let admin = app.admin().await;
    let close = ms(datetime!(2026-10-30 15:40 +05:30));
    let off = app.call(Method::GET, STATUS, &admin, None).await;
    assert_eq!(off.status, 200, "{}", off.text);
    assert_eq!(
        off.body,
        json!({
            "trading_day": true, "session_open": true,
            "opens_ts": ms(datetime!(2026-10-30 09:15 +05:30)), "closes_ts": close,
            "hold_on": false, "work_held": false,
            "held_jobs": 0, "queued_work_starts_ts": null, "holidays_entered": false,
        })
    );
    let switched = json!({"value": true});
    let put = app.call(Method::PUT, HOLD, &admin, Some(switched)).await;
    assert_eq!(put.status, 200, "{}", put.text);
    let on = app.call(Method::GET, STATUS, &admin, None).await;
    assert_eq!(
        (&on.body["hold_on"], &on.body["work_held"]),
        (&json!(true), &json!(true)),
        "{}",
        on.text
    );
    assert_eq!(on.body["session_open"], true);
    assert_eq!(on.body["queued_work_starts_ts"], close);
    app.stop().await;
}
