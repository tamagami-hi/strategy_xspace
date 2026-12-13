use crate::app::{Auth, Reply, TestApp};
use crate::archive::fixtures;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::jobs::queue::{self, Kind};
use std::time::Duration as Wait;
use time::Duration;

const LOTS: &str = "/api/v1/admin/lot-sizes";
const CHARGES: &str = "/api/v1/admin/charges";
const SESSIONS: &str = "/api/v1/admin/sessions";

fn code(reply: &Reply) -> (u16, Option<&str>) {
    (reply.status, reply.body["error"]["code"].as_str())
}

fn paths(reply: &Reply) -> Vec<&str> {
    reply.body["error"]["details"]
        .as_array()
        .map(|details| {
            details
                .iter()
                .map(|detail| detail["path"].as_str().unwrap())
                .collect()
        })
        .unwrap_or_default()
}

async fn call(
    app: &TestApp,
    auth: &Auth,
    method: Method,
    path: &str,
    body: Option<Value>,
) -> Reply {
    app.call(method, path, auth, body).await
}

async fn audited(app: &TestApp, action: &str) -> Vec<(String, Option<Value>)> {
    sqlx::query_as("select target_id, detail from audit_events where action = $1 order by id")
        .bind(action)
        .fetch_all(&app.pool)
        .await
        .unwrap()
}

async fn entered_then_changed_then_verified(
    app: &TestApp,
    admin: &Auth,
    route: &str,
    entry: Value,
    change: Value,
) -> Value {
    let entered = call(app, admin, Method::POST, route, Some(entry.clone())).await;
    assert_eq!(entered.status, 201, "{route}: {}", entered.text);
    assert_eq!(entered.body["source"], "entered by admin", "{route}");
    assert_eq!(entered.body["verified"], false, "{route}");
    let id = entered.body["id"].as_i64().unwrap();
    let again = call(app, admin, Method::POST, route, Some(entry)).await;
    assert_eq!(code(&again), (409, Some("conflict")), "{route}");
    let row = format!("{route}/{id}");
    let verified = call(app, admin, Method::POST, &format!("{row}/verify"), None).await;
    assert_eq!(verified.status, 200, "{route}: {}", verified.text);
    assert_eq!(verified.body["verified"], true, "{route}");
    assert!(
        verified.body["verified_ts"].as_i64().unwrap() > 0,
        "{route}"
    );
    let changed = call(app, admin, Method::PATCH, &row, Some(change)).await;
    assert_eq!(changed.status, 200, "{route}: {}", changed.text);
    assert_eq!(
        changed.body["verified"], false,
        "{route}: a change needs a new check"
    );
    let listed = call(app, admin, Method::GET, route, None).await;
    assert_eq!(listed.status, 200, "{route}");
    let found = listed.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == id)
        .cloned()
        .unwrap();
    assert_eq!(found, changed.body, "{route}");
    let missing = format!("{route}/999999");
    let body = Some(found.clone());
    assert_eq!(
        code(&call(app, admin, Method::PATCH, &missing, body).await).0,
        404
    );
    let verify_missing = format!("{missing}/verify");
    assert_eq!(
        code(&call(app, admin, Method::POST, &verify_missing, None).await).0,
        404
    );
    changed.body
}

#[tokio::test]
async fn lot_sizes_are_listed_entered_verified_and_changed_with_their_audit() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let seeded = call(&app, &admin, Method::GET, LOTS, None).await;
    assert_eq!(seeded.status, 200, "{}", seeded.text);
    assert_eq!(seeded.body["items"].as_array().unwrap().len(), 22);
    let first = &seeded.body["items"][0];
    assert_eq!(first["underlying"], "BANKEX");
    assert_eq!(first["verified"], false);
    assert!(
        first["note"]
            .as_str()
            .unwrap()
            .starts_with("indian-market-costs-and-contracts.md")
    );
    let entry = json!({"underlying": "RELIANCE", "instrument_kind": "stock_future",
                       "lot_size": 500, "first_expiry": "2026-11-01"});
    let change = json!({"underlying": "RELIANCE", "instrument_kind": "stock_future",
                        "lot_size": 250, "first_expiry": "2026-11-01", "note": "halved"});
    let row = entered_then_changed_then_verified(&app, &admin, LOTS, entry, change).await;
    assert_eq!(
        (
            row["lot_size"].as_i64(),
            row["first_expiry"].as_str(),
            row["note"].as_str()
        ),
        (Some(250), Some("2026-11-01"), Some("halved"))
    );
    let id = row["id"].as_i64().unwrap().to_string();
    for action in ["lot_size_entered", "lot_size_verified", "lot_size_changed"] {
        let events = audited(&app, action).await;
        assert_eq!(events.len(), 1, "{action}");
        assert_eq!(events[0].0, id, "{action}");
    }
    let changed = &audited(&app, "lot_size_changed").await[0].1;
    let changed = changed.as_ref().unwrap();
    assert_eq!(
        (
            changed["was"]["lot_size"].as_i64(),
            changed["now"]["lot_size"].as_i64()
        ),
        (Some(500), Some(250))
    );
    let bad = json!({"underlying": " ", "instrument_kind": "equity_intraday",
                     "lot_size": 0, "first_expiry": "November"});
    let refused = call(&app, &admin, Method::POST, LOTS, Some(bad)).await;
    assert_eq!(code(&refused), (400, Some("validation_failed")));
    assert_eq!(
        paths(&refused),
        ["underlying", "instrument_kind", "lot_size", "first_expiry"]
    );
    app.stop().await;
}

#[tokio::test]
async fn charge_rates_are_entered_exactly_verified_and_changed_with_their_audit() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let seeded = call(&app, &admin, Method::GET, CHARGES, None).await;
    assert_eq!(seeded.status, 200, "{}", seeded.text);
    assert_eq!(seeded.body["items"].as_array().unwrap().len(), 94);
    let gst = seeded.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["component"] == "gst")
        .unwrap();
    assert_eq!(gst["rate_ppb"], 180_000_000);
    assert_eq!(gst["rate_pct"], "18.00");
    assert!(
        gst["applies_to"]
            .as_array()
            .unwrap()
            .contains(&json!("brokerage"))
    );
    let entry = json!({"exchange": "BSE", "instrument_kind": "stock_future", "component": "clearing",
                       "side": "both", "basis": "turnover", "rate_pct": "0.0000001",
                       "effective_from": "2026-11-02"});
    let change = json!({"exchange": "BSE", "instrument_kind": "stock_future", "component": "clearing",
                        "side": "both", "basis": "turnover", "rate_pct": "0.0005",
                        "effective_from": "2026-11-02", "note": "the clearing house's rate"});
    let row = entered_then_changed_then_verified(&app, &admin, CHARGES, entry, change).await;
    assert_eq!(
        (row["rate_ppb"].as_i64(), row["rate_pct"].as_str()),
        (Some(5_000), Some("0.0005"))
    );
    assert!(row["applies_to"].is_null());
    let first = audited(&app, "charge_rate_entered").await;
    assert_eq!(first[0].1.as_ref().unwrap()["rate_ppb"], 1);
    assert_eq!(audited(&app, "charge_rate_verified").await.len(), 1);
    assert_eq!(audited(&app, "charge_rate_changed").await.len(), 1);
    let on_charges = json!({"exchange": "NSE", "instrument_kind": "index_option", "component": "gst",
                            "side": "both", "basis": "charges", "rate_pct": "18",
                            "applies_to": ["brokerage", "exchange_txn"], "effective_from": "2027-04-01"});
    let gst = call(&app, &admin, Method::POST, CHARGES, Some(on_charges)).await;
    assert_eq!(gst.status, 201, "{}", gst.text);
    assert_eq!(gst.body["applies_to"], json!(["brokerage", "exchange_txn"]));
    let bad = json!({"exchange": "MCX", "instrument_kind": "equity", "component": "vat",
                     "side": "either", "basis": "notional", "rate_pct": "a lot",
                     "applies_to": ["tips"], "effective_from": "2026-13-01"});
    let refused = call(&app, &admin, Method::POST, CHARGES, Some(bad)).await;
    assert_eq!(code(&refused), (400, Some("validation_failed")));
    assert_eq!(
        paths(&refused),
        [
            "exchange",
            "instrument_kind",
            "component",
            "side",
            "basis",
            "rate_pct",
            "applies_to",
            "effective_from"
        ]
    );
    app.stop().await;
}

#[tokio::test]
async fn sessions_are_entered_verified_and_changed_and_a_close_before_the_open_is_refused() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let seeded = call(&app, &admin, Method::GET, SESSIONS, None).await;
    assert_eq!(seeded.status, 200, "{}", seeded.text);
    assert_eq!(seeded.body["items"].as_array().unwrap().len(), 9);
    let entry = json!({"exchange": "NSE", "segment": "fo", "open": "09:15",
                       "close": "15:30", "effective_from": "2027-01-04"});
    let change = json!({"exchange": "NSE", "segment": "fo", "open": "09:15:00", "close": "15:45",
                        "expiring_index_close": "15:30", "effective_from": "2027-01-04"});
    let row = entered_then_changed_then_verified(&app, &admin, SESSIONS, entry, change).await;
    assert_eq!(
        (
            row["open"].as_str(),
            row["close"].as_str(),
            row["expiring_index_close"].as_str()
        ),
        (Some("09:15:00"), Some("15:45:00"), Some("15:30:00"))
    );
    for action in ["session_entered", "session_verified", "session_changed"] {
        assert_eq!(audited(&app, action).await.len(), 1, "{action}");
    }
    let backwards = json!({"exchange": "BSE", "segment": "fo", "open": "15:30",
                           "close": "09:15", "effective_from": "2027-01-04"});
    let refused = call(&app, &admin, Method::POST, SESSIONS, Some(backwards)).await;
    assert_eq!(paths(&refused), ["close"]);
    let late = json!({"exchange": "BSE", "segment": "fo", "open": "09:15", "close": "15:30",
                      "expiring_index_close": "15:45", "effective_from": "2027-01-04"});
    let refused = call(&app, &admin, Method::POST, SESSIONS, Some(late)).await;
    assert_eq!(paths(&refused), ["expiring_index_close"]);
    let bad = json!({"exchange": "NYSE", "segment": "night", "open": "25:00",
                     "close": "noon", "effective_from": "soon"});
    let refused = call(&app, &admin, Method::POST, SESSIONS, Some(bad)).await;
    assert_eq!(
        paths(&refused),
        ["exchange", "segment", "open", "close", "effective_from"]
    );
    app.stop().await;
}

async fn registered(app: &TestApp) {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(10);
    loop {
        let open: i64 = sqlx::query_scalar(
            "select count(*) from jobs where kind = 'registry_check' and status <> 'done'",
        )
        .fetch_one(&app.pool)
        .await
        .unwrap();
        if open == 0 {
            tokio::time::sleep(Wait::from_millis(100)).await;
            return;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "registry_check did not finish"
        );
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
}

fn nifty_option_codes(reply: &Reply) -> Vec<String> {
    let nifty = reply.body["underlyings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["name"] == "NIFTY")
        .unwrap();
    let options = nifty["instruments"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["instrument"] == "options")
        .unwrap();
    options["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .map(|reason| reason["code"].as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn each_change_to_the_lot_sizes_the_charges_or_the_sessions_rebuilds_the_catalogue() {
    let archive = fixtures();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap()))]).await;
    let admin = app.admin().await;
    registered(&app).await;
    sqlx::query(
        "delete from lot_sizes where underlying = 'NIFTY' and instrument_kind = 'index_option'",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    let mut connection = app.pool.acquire().await.unwrap();
    queue::enqueue(
        &mut connection,
        None,
        Kind::RegistryCheck,
        &json!({}),
        app.clock.now(),
    )
    .await
    .unwrap();
    drop(connection);
    registered(&app).await;
    let underlyings = "/api/v1/market/underlyings";
    let without = call(&app, &admin, Method::GET, underlyings, None).await;
    assert_eq!(nifty_option_codes(&without), ["no_lot_size"]);
    app.clock.advance(Duration::minutes(1));
    let lot = json!({"underlying": "NIFTY", "instrument_kind": "index_option",
                     "lot_size": 65, "first_expiry": "2026-01-06"});
    assert_eq!(
        call(&app, &admin, Method::POST, LOTS, Some(lot))
            .await
            .status,
        201
    );
    let with = call(&app, &admin, Method::GET, underlyings, None).await;
    assert_eq!(nifty_option_codes(&with), Vec::<String>::new());
    assert_eq!(
        with.body["as_of_ts"],
        app.clock.now().unix_timestamp() * 1000
    );
    let charges = call(&app, &admin, Method::GET, CHARGES, None).await;
    let charge = charges.body["items"][0].clone();
    let sessions = call(&app, &admin, Method::GET, SESSIONS, None).await;
    let session = sessions.body["items"][0].clone();
    for (route, row) in [(CHARGES, charge), (SESSIONS, session)] {
        app.clock.advance(Duration::minutes(1));
        let path = format!("{route}/{}", row["id"]);
        let changed = call(&app, &admin, Method::PATCH, &path, Some(row)).await;
        assert_eq!(changed.status, 200, "{route}: {}", changed.text);
        let after = call(&app, &admin, Method::GET, underlyings, None).await;
        assert_eq!(
            after.body["as_of_ts"],
            app.clock.now().unix_timestamp() * 1000,
            "{route}"
        );
    }
    app.clock.advance(Duration::minutes(1));
    let session =
        call(&app, &admin, Method::GET, SESSIONS, None).await.body["items"][0]["id"].clone();
    let verify = format!("{SESSIONS}/{session}/verify");
    assert_eq!(
        call(&app, &admin, Method::POST, &verify, None).await.status,
        200
    );
    let after = call(&app, &admin, Method::GET, underlyings, None).await;
    assert_eq!(
        after.body["as_of_ts"],
        app.clock.now().unix_timestamp() * 1000
    );
    let user = app.user(&admin, "teammate").await;
    for (method, path) in [
        (Method::GET, LOTS.to_string()),
        (Method::POST, CHARGES.to_string()),
        (Method::PATCH, format!("{SESSIONS}/1")),
        (Method::POST, format!("{LOTS}/1/verify")),
    ] {
        let refused = call(&app, &user, method, &path, Some(json!({}))).await;
        assert_eq!(code(&refused), (403, Some("forbidden")), "{path}");
    }
    app.stop().await;
}
