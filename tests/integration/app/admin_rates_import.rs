use crate::app::{Reply, TestApp};
use crate::rate_import::{audited, imports, once_ended, rates_app, rates_case};
use reqwest::Method;
use serde_json::{Value, json};
use time::Duration;
use time::OffsetDateTime;
use time::macros::datetime;

const STATUS: &str = "/api/v1/admin/rates/import";
const RATES: &str = "/api/v1/admin/risk-free-rates";
const THURSDAY_MORNING: OffsetDateTime = datetime!(2026-12-10 11:00:00 +05:30);
const THURSDAY_EVENING: OffsetDateTime = datetime!(2026-12-10 18:00:00 +05:30);

async fn call(app: &TestApp, method: Method, path: &str, body: Option<Value>) -> Reply {
    let admin = app.admin().await;
    app.call(method, path, &admin, body).await
}

async fn enter(app: &TestApp, effective_from: &str, rate_pct: &str) -> i64 {
    let body = json!({ "effective_from": effective_from, "rate_pct": rate_pct });
    let entered = call(app, Method::POST, RATES, Some(body)).await;
    assert_eq!(entered.status, 201, "{}", entered.text);
    entered.body["id"].as_i64().unwrap()
}

async fn reminders(app: &TestApp) -> Value {
    call(app, Method::GET, "/api/v1/auth/me", None).await.body["reminders"].clone()
}

async fn agreeing(app: &TestApp) -> Value {
    call(app, Method::GET, STATUS, None).await.body["agree"].clone()
}

#[tokio::test]
async fn without_the_folder_the_import_is_unconfigured() {
    let app = TestApp::start().await;
    let asked = call(&app, Method::POST, STATUS, None).await;
    assert_eq!(asked.status, 422, "{}", asked.text);
    let status = call(&app, Method::GET, STATUS, None).await;
    assert_eq!(status.status, 200);
    assert_eq!(status.body["configured"], false);
    assert_eq!(status.body["last"], Value::Null);
    assert_eq!(status.body["disagreements"], json!([]));
    assert_eq!(status.body["agree"], json!([]));
    app.stop().await;
}

#[tokio::test]
async fn import_now_queues_one_which_waits_for_the_close() {
    let folder = rates_case("forward");
    let app = rates_app(THURSDAY_MORNING, folder.path()).await;
    let asked = call(&app, Method::POST, STATUS, None).await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    let job = asked.body["job_id"].as_str().unwrap().to_string();
    assert_eq!(call(&app, Method::POST, STATUS, None).await.status, 409);
    let requested = audited(&app, "rate_import_requested").await;
    assert_eq!(requested[0].0.as_deref(), Some(job.as_str()));
    assert_eq!(
        requested[0].1.get("asked_by"),
        None,
        "the actor names who asked, so the detail carries no user id"
    );
    assert!(requested[0].1["sha256"]["changes"].is_string());
    let waiting = call(&app, Method::GET, STATUS, None).await.body;
    assert_eq!(
        (
            waiting["waiting"].clone(),
            waiting["folder_changed"].clone()
        ),
        (json!(true), json!(false))
    );
    app.clock.advance(Duration::hours(7));
    once_ended(&app, 1).await;
    let status = call(&app, Method::GET, STATUS, None).await.body;
    assert_eq!(status["last"]["job_id"], job);
    assert_eq!(status["last"]["status"], "done");
    let summary = &status["last"]["summary"];
    assert_eq!(summary["entered"][0]["effective_from"], "2026-10-07");
    assert_eq!(summary["entered"][0]["basis"], "mpc_decision");
    assert_eq!(
        summary["newest_week"],
        json!({ "week_ended": "2026-11-27", "rate_ppb": 55_000_000 })
    );
    assert_eq!(status["waiting"], false);
    assert_eq!(
        imports(&app).await.len(),
        1,
        "the close queues none for the same files"
    );
    app.stop().await;
}

#[tokio::test]
async fn a_correction_clears_its_disagreement_at_once() {
    let folder = rates_case("observed");
    let app = rates_app(THURSDAY_MORNING, folder.path()).await;
    let wrong = enter(&app, "2025-12-05", "5.50").await;
    enter(&app, "2026-10-07", "5.50").await;
    app.clock.advance(Duration::hours(7));
    once_ended(&app, 1).await;
    let status = call(&app, Method::GET, STATUS, None).await.body;
    let found = &status["disagreements"];
    assert_eq!(found.as_array().map(Vec::len), Some(1), "{found}");
    assert_eq!(
        (found[0]["kind"].as_str(), found[0]["week_ended"].as_str()),
        (Some("observed"), Some("2026-10-02"))
    );
    assert_eq!(found[0]["row"]["id"], wrong);
    let market = call(&app, Method::GET, "/api/v1/admin/market", None)
        .await
        .body;
    assert_eq!(market["rate_import"]["open"], 1);
    let fix = json!({ "rate_pct": "5.25", "note": "RBI's Table 5 reads 5.25" });
    let fixed = call(&app, Method::PATCH, &format!("{RATES}/{wrong}"), Some(fix)).await;
    assert_eq!(fixed.status, 200, "{}", fixed.text);
    let status = call(&app, Method::GET, STATUS, None).await.body;
    assert_eq!(status["disagreements"], json!([]));
    assert_eq!(status["open"], 0);
    app.stop().await;
}

#[tokio::test]
async fn an_imported_row_that_agrees_with_rbi_is_still_verified_by_hand() {
    let folder = rates_case("forward");
    let app = rates_app(THURSDAY_EVENING, folder.path()).await;
    once_ended(&app, 1).await;
    let listed = call(&app, Method::GET, RATES, None).await.body;
    let row = &listed["items"][0];
    assert_eq!(
        (row["source"].as_str(), &row["entered_by"]),
        (Some("rbi_import"), &Value::Null)
    );
    assert_eq!(row["verified"], Value::Null);
    assert_eq!(row["evidence"]["previous_pct"], 5.25);
    let id = row["id"].as_i64().unwrap();
    assert_eq!(agreeing(&app).await, json!([id]));
    let verified = call(&app, Method::POST, &format!("{RATES}/{id}/verify"), None).await;
    assert_eq!(verified.status, 200, "{}", verified.text);
    assert_eq!(verified.body["verified"]["by"]["username"], "admin");
    assert_eq!(
        audited(&app, "risk_free_rate_verified").await[0].0,
        Some(id.to_string())
    );
    let listed = call(&app, Method::GET, RATES, None).await.body;
    assert_eq!(
        listed["items"][0]["verified"]["by"]["username"], "admin",
        "the list says so too"
    );
    assert_eq!(agreeing(&app).await, json!([id]));
    let fix = json!({ "rate_pct": "5.75", "note": "a test of the correction" });
    let fixed = call(&app, Method::PATCH, &format!("{RATES}/{id}"), Some(fix)).await;
    assert_eq!(fixed.body["source"], "admin");
    assert_eq!(fixed.body["entered_by"]["username"], "admin");
    assert_eq!(fixed.body["verified"], Value::Null);
    assert_eq!(agreeing(&app).await, json!([]), "the corrected row differs");
    app.stop().await;
}

#[tokio::test]
async fn an_admins_own_row_is_verified_by_hand_and_audited() {
    let app = TestApp::start().await;
    let own = enter(&app, "2026-10-30", "6.00").await;
    let path = format!("{RATES}/{own}/verify");
    let verified = call(&app, Method::POST, &path, None).await;
    assert_eq!(verified.status, 200, "{}", verified.text);
    assert_eq!(verified.body["source"], "admin");
    assert_eq!(verified.body["entered_by"]["username"], "admin");
    assert_eq!(verified.body["verified"]["by"]["username"], "admin");
    let detail = json!({ "effective_from": "2026-10-30", "rate_ppb": 60_000_000 });
    assert_eq!(
        audited(&app, "risk_free_rate_verified").await,
        [(Some(own.to_string()), detail)]
    );
    let missing = format!("{RATES}/99999/verify");
    let refused = call(&app, Method::POST, &missing, None).await;
    assert_eq!(refused.status, 404);
    app.stop().await;
}

#[tokio::test]
async fn a_failed_import_and_a_stale_rate_are_the_admins_reminders() {
    let folder = rates_case("torn");
    let app = rates_app(THURSDAY_EVENING, folder.path()).await;
    once_ended(&app, 1).await;
    let shown = reminders(&app).await;
    let failed = shown
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["kind"] == "rate_import_failed");
    let failed = failed.unwrap_or_else(|| panic!("no reminder: {shown}"));
    assert!(failed["error"].as_str().unwrap().contains("torn"));
    assert!(
        shown.to_string().contains("risk_free_rate_stale"),
        "{shown}"
    );
    app.stop().await;
}

#[tokio::test]
async fn an_import_that_read_a_recent_fetch_keeps_the_rate_fresh_for_8_days() {
    let folder = rates_case("forward");
    let app = rates_app(THURSDAY_EVENING, folder.path()).await;
    once_ended(&app, 1).await;
    assert_eq!(reminders(&app).await, json!([]));
    app.clock.advance(Duration::days(5));
    assert_eq!(
        reminders(&app).await,
        json!([]),
        "7 days and 9 hours after the fetch"
    );
    app.clock.advance(Duration::days(1));
    let stale = reminders(&app).await;
    assert_eq!(stale[0]["kind"], "risk_free_rate_stale", "{stale}");
    assert_eq!(stale[0]["last_entered_ts"], Value::Null);
    assert!(stale[0]["last_fetched_ts"].is_i64(), "{stale}");
    let held = &stale[0]["in_force"];
    assert_eq!(
        (&held["effective_from"], &held["rate_ppb"]),
        (&json!("2026-10-07"), &json!(55_000_000)),
        "the imported rate is in force though no admin entered one: {stale}"
    );
    app.stop().await;
}
