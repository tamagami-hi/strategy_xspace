use crate::app::{Reply, TestApp};
use crate::rate_import::{once_ended, rates_app, rates_case};
use reqwest::Method;
use serde_json::{Value, json};
use std::path::Path;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const STATUS: &str = "/api/v1/admin/rates/import";
const RATES: &str = "/api/v1/admin/risk-free-rates";
const THURSDAY_EVENING: OffsetDateTime = datetime!(2026-12-10 18:00:00 +05:30);
const THURSDAY_EVENING_IN_UTC: OffsetDateTime = datetime!(2026-12-10 12:30:00 UTC);
const R525: i64 = 52_500_000;
const R550: i64 = 55_000_000;
const R600: i64 = 60_000_000;

async fn call(app: &TestApp, method: Method, path: &str, body: Option<Value>) -> Reply {
    let admin = app.admin().await;
    app.call(method, path, &admin, body).await
}

async fn entered(app: &TestApp, effective_from: &str, rate_pct: &str) -> i64 {
    let body = json!({ "effective_from": effective_from, "rate_pct": rate_pct });
    let entered = call(app, Method::POST, RATES, Some(body)).await;
    assert_eq!(entered.status, 201, "{}", entered.text);
    entered.body["id"].as_i64().unwrap()
}

async fn check(app: &TestApp) -> Value {
    call(app, Method::GET, STATUS, None).await.body["check"].clone()
}

fn row(id: i64, effective_from: &str, rate_ppb: i64) -> Value {
    json!({ "id": id, "effective_from": effective_from, "rate_ppb": rate_ppb })
}

fn week(app: &TestApp, rbi_ppb: i64, row: Value) -> Value {
    json!({
        "week_ended": "2026-11-27",
        "rbi_ppb": rbi_ppb,
        "row": row,
        "read_ts": app.clock.now_unix() * 1000,
    })
}

#[tokio::test]
async fn with_no_file_read_a_rate_is_in_force_or_not_and_never_checked() {
    let app = TestApp::start_at(THURSDAY_EVENING_IN_UTC, &[]).await;
    let none = json!({ "answer": "no_rate", "in_force": null, "week": null });
    assert_eq!(check(&app).await, none);
    entered(&app, "2026-12-11", "6.00").await;
    assert_eq!(check(&app).await, none, "tomorrow's rate is not in force");
    let id = entered(&app, "2026-12-04", "5.50").await;
    let held = row(id, "2026-12-04", R550);
    let unchecked = json!({ "answer": "not_checked", "in_force": held, "week": null });
    assert_eq!(check(&app).await, unchecked);
    app.clock.advance(Duration::minutes(6 * 60 + 30));
    assert_eq!(
        check(&app).await["in_force"]["effective_from"],
        "2026-12-11",
        "half past midnight in India"
    );
    app.stop().await;
}

#[tokio::test]
async fn the_rate_compared_is_the_one_in_force_when_the_newest_week_ended() {
    let folder = rates_case("agree");
    let app = rates_app(THURSDAY_EVENING, folder.path()).await;
    once_ended(&app, 1).await;
    let listed = call(&app, Method::GET, RATES, None).await.body;
    let october = listed["items"][0]["id"].as_i64().unwrap();
    let held = row(october, "2026-10-07", R550);
    let same = |in_force: Value| {
        let week = week(&app, R550, held.clone());
        json!({ "answer": "same", "in_force": in_force, "week": week })
    };
    assert_eq!(check(&app).await, same(held.clone()));
    let december = entered(&app, "2026-12-04", "6.00").await;
    let later = row(december, "2026-12-04", R600);
    assert_eq!(check(&app).await, same(later.clone()));
    let wrong = json!({ "rate_pct": "5.25", "note": "a test of the difference" });
    let path = format!("{RATES}/{october}");
    call(&app, Method::PATCH, &path, Some(wrong)).await;
    let differs = json!({
        "answer": "different",
        "in_force": later,
        "week": week(&app, R550, row(october, "2026-10-07", R525)),
    });
    assert_eq!(check(&app).await, differs, "at once, with no new import");
    app.stop().await;
}

fn torn(folder: &Path) {
    let observations = folder.join("observations.jsonl");
    let text = std::fs::read_to_string(&observations).unwrap();
    std::fs::write(&observations, format!("{text}{{")).unwrap();
}

#[tokio::test]
async fn a_failed_import_leaves_the_last_weeks_answer_standing() {
    let folder = rates_case("agree");
    let app = rates_app(THURSDAY_EVENING, folder.path()).await;
    once_ended(&app, 1).await;
    let before = check(&app).await;
    torn(folder.path());
    app.clock.advance(Duration::minutes(1));
    assert_eq!(once_ended(&app, 2).await.1, "failed");
    let status = call(&app, Method::GET, STATUS, None).await.body;
    assert_eq!(status["last"]["status"], "failed");
    assert_eq!(status["check"], before);
    app.stop().await;
}

#[tokio::test]
async fn a_week_with_no_rate_in_force_then_differs() {
    let folder = rates_case("undated");
    let app = rates_app(THURSDAY_EVENING, folder.path()).await;
    once_ended(&app, 1).await;
    let found = check(&app).await;
    assert_eq!(found["answer"], "no_rate", "{found}");
    assert_eq!(found["week"], week(&app, R550, Value::Null));
    entered(&app, "2026-12-04", "5.50").await;
    let found = check(&app).await;
    assert_eq!(found["answer"], "different", "{found}");
    assert_eq!(found["week"]["row"], Value::Null);
    app.stop().await;
}
