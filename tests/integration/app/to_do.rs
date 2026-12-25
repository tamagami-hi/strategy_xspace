use crate::app::{Auth, Reply, START, TestApp};
use crate::rate_import::{once_ended, rates_app, rates_case};
use reqwest::Method;
use serde_json::{Value, json};
use sqlx::PgPool;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const SPLITS: &str = "/api/v1/admin/stock-splits";
const HOLIDAYS: &str = "/api/v1/admin/holidays";
const RATES: &str = "/api/v1/admin/risk-free-rates";
const CHARGES: &str = "/api/v1/admin/charges";
const A_SECOND_TO_DECEMBER: OffsetDateTime = datetime!(2026-11-30 23:59:59 +05:30);
const A_SECOND_TO_APRIL: OffsetDateTime = datetime!(2027-03-31 23:59:59 +05:30);
const A_SECOND_TO_OCTOBER: OffsetDateTime = datetime!(2027-09-30 23:59:59 +05:30);
const THURSDAY_EVENING: OffsetDateTime = datetime!(2026-12-10 18:00:00 +05:30);

pub async fn to_do(app: &TestApp, auth: &Auth) -> Vec<Value> {
    let me = app.call(Method::GET, "/api/v1/auth/me", auth, None).await;
    assert_eq!(me.status, 200, "{}", me.text);
    let listed = me.body["to_do"].as_array().cloned();
    listed.unwrap_or_else(|| panic!("nothing says what is to do: {}", me.text))
}

pub async fn of_kind(app: &TestApp, kind: &str) -> Vec<Value> {
    let every = to_do(app, &app.admin().await).await;
    every
        .into_iter()
        .filter(|each| each["kind"] == kind)
        .collect()
}

async fn sent(app: &TestApp, method: Method, path: &str, body: Option<Value>) -> Reply {
    let reply = app.call(method, path, &app.admin().await, body).await;
    assert!(reply.status < 300, "{path}: {}", reply.text);
    reply
}

async fn proposed(pool: &PgPool, symbol: &str, kind: Option<&str>) -> i64 {
    sqlx::query_scalar(
        "insert into stock_splits (symbol, first_day, new_shares, old_shares, kind, source, \
         entered_at) values ($1, '2026-11-30', 2, 1, $2, 'nse', now()) returning id",
    )
    .bind(symbol)
    .bind(kind)
    .fetch_one(pool)
    .await
    .unwrap()
}

fn to_confirm(symbol: &str, kind: Option<&str>) -> Value {
    json!({"kind": "split_to_confirm", "split": {"symbol": symbol, "first_day": "2026-11-30",
        "new_shares": 2, "old_shares": 1, "kind": kind}})
}

#[tokio::test]
async fn a_split_waits_for_the_admin_until_it_is_confirmed_or_removed() {
    let app = TestApp::start().await;
    let techm = proposed(&app.pool, "TECHM", None).await;
    let wipro = proposed(&app.pool, "WIPRO", Some("bonus")).await;
    let both = [
        to_confirm("TECHM", None),
        to_confirm("WIPRO", Some("bonus")),
    ];
    assert_eq!(of_kind(&app, "split_to_confirm").await, both);
    let seen =
        json!({"first_day": "2026-11-30", "new_shares": 2, "old_shares": 1, "kind": "bonus"});
    let confirming = format!("{SPLITS}/{techm}/confirm");
    sent(&app, Method::POST, &confirming, Some(seen)).await;
    assert_eq!(of_kind(&app, "split_to_confirm").await, both[1..]);
    sent(&app, Method::DELETE, &format!("{SPLITS}/{wipro}"), None).await;
    assert_eq!(of_kind(&app, "split_to_confirm").await, [Value::Null; 0]);
    app.stop().await;
}

#[tokio::test]
async fn a_plain_user_is_never_told_what_the_admin_has_to_do() {
    let app = TestApp::start_at(A_SECOND_TO_APRIL + Duration::seconds(1), &[]).await;
    proposed(&app.pool, "TECHM", None).await;
    let admin = app.admin().await;
    let ben = app.user(&admin, "ben").await;
    let kinds: Vec<Value> = to_do(&app, &admin).await;
    let kinds: Vec<&str> = kinds
        .iter()
        .filter_map(|each| each["kind"].as_str())
        .collect();
    assert_eq!(
        kinds,
        ["split_to_confirm", "holidays_missing", "charges_to_check"]
    );
    assert_eq!(to_do(&app, &ben).await, [Value::Null; 0]);
    app.stop().await;
}

fn missing(year: i32, exchanges: &[&str]) -> Value {
    json!({"kind": "holidays_missing", "year": year, "exchanges": exchanges})
}

async fn holiday(app: &TestApp, date: &str, exchange: &str) {
    let day = json!({"date": date, "exchange": exchange, "description": "a day", "source": "NSE"});
    sent(app, Method::POST, HOLIDAYS, Some(day)).await;
}

#[tokio::test]
async fn the_next_year_s_holidays_are_asked_for_from_december_and_this_year_s_at_any_time() {
    let app = TestApp::start_at(A_SECOND_TO_DECEMBER, &[]).await;
    let asked = |app| of_kind(app, "holidays_missing");
    assert_eq!(asked(&app).await, [missing(2026, &["NSE", "BSE"])]);
    holiday(&app, "2026-12-25", "NSE").await;
    assert_eq!(asked(&app).await, [missing(2026, &["BSE"])]);
    holiday(&app, "2026-12-25", "BSE").await;
    assert_eq!(asked(&app).await, [Value::Null; 0]);
    app.clock.advance(Duration::seconds(1));
    assert_eq!(asked(&app).await, [missing(2027, &["NSE", "BSE"])]);
    holiday(&app, "2027-01-26", "BSE").await;
    assert_eq!(asked(&app).await, [missing(2027, &["NSE"])]);
    holiday(&app, "2027-01-26", "NSE").await;
    assert_eq!(asked(&app).await, [Value::Null; 0]);
    app.stop().await;
}

#[tokio::test]
async fn a_repo_rate_change_without_a_date_is_asked_for_until_its_row_is_entered() {
    let folder = rates_case("undated");
    let app = rates_app(THURSDAY_EVENING, folder.path()).await;
    once_ended(&app, 1).await;
    let undated = json!({"kind": "rate_change_undated", "rate_ppb": 55_000_000,
        "last_week_before": "2026-10-02", "first_week_at_rate": "2026-10-09"});
    assert_eq!(of_kind(&app, "rate_change_undated").await, [undated]);
    let rate = json!({"effective_from": "2026-10-07", "rate_pct": "5.50"});
    sent(&app, Method::POST, RATES, Some(rate)).await;
    assert_eq!(of_kind(&app, "rate_change_undated").await, [Value::Null; 0]);
    app.stop().await;
}

#[tokio::test]
async fn an_import_that_can_no_longer_be_read_never_keeps_the_admin_out() {
    let app = TestApp::start().await;
    sqlx::query(
        "insert into jobs (id, kind, target, status, progress, created_at, finished_at) values \
         (gen_random_uuid(), 'rate_import', '{}', 'done', $1, now(), now())",
    )
    .bind(json!({"files": {"changes": "torn", "observations": null}}))
    .execute(&app.pool)
    .await
    .unwrap();
    assert_eq!(of_kind(&app, "rate_change_undated").await, [Value::Null; 0]);
    app.stop().await;
}

fn charges_from(day: &str) -> Value {
    json!({"kind": "charges_to_check", "from": day})
}

#[tokio::test]
async fn the_charges_are_to_be_looked_at_in_the_week_they_usually_change() {
    for (before, day) in [
        (A_SECOND_TO_APRIL, "2027-04-01"),
        (A_SECOND_TO_OCTOBER, "2027-10-01"),
    ] {
        let app = TestApp::start_at(before, &[]).await;
        let asked = |app| of_kind(app, "charges_to_check");
        assert_eq!(asked(&app).await, [Value::Null; 0], "before {day}");
        app.clock.advance(Duration::seconds(1));
        assert_eq!(asked(&app).await, [charges_from(day)]);
        app.clock.advance(Duration::days(7) - Duration::seconds(1));
        assert_eq!(
            asked(&app).await,
            [charges_from(day)],
            "the last of the week"
        );
        app.clock.advance(Duration::seconds(1));
        assert_eq!(asked(&app).await, [Value::Null; 0], "the week after {day}");
        app.stop().await;
    }
}

#[tokio::test]
async fn a_charge_entered_from_the_day_they_change_ends_the_look() {
    let app = TestApp::start_at(A_SECOND_TO_APRIL + Duration::days(2), &[]).await;
    let row = |from: &str| {
        json!({"exchange": "BSE", "instrument_kind": "stock_future", "component": "clearing",
            "side": "both", "basis": "turnover", "rate_pct": "0.0001", "effective_from": from})
    };
    sent(&app, Method::POST, CHARGES, Some(row("2027-03-31"))).await;
    let told = of_kind(&app, "charges_to_check").await;
    assert_eq!(
        told,
        [charges_from("2027-04-01")],
        "a row from the day before"
    );
    sent(&app, Method::POST, CHARGES, Some(row("2027-04-01"))).await;
    assert_eq!(of_kind(&app, "charges_to_check").await, [Value::Null; 0]);
    app.stop().await;
}

#[tokio::test]
async fn what_is_to_do_stands_beside_the_reminders_and_changes_none() {
    let app = TestApp::start_at(START, &[]).await;
    let admin = app.admin().await;
    let me = app.call(Method::GET, "/api/v1/auth/me", &admin, None).await;
    let stale =
        json!([{"kind": "risk_free_rate_stale", "last_entered_ts": null, "last_fetched_ts": null}]);
    assert_eq!(me.body["reminders"], stale);
    assert_eq!(me.body["to_do"], json!([missing(2026, &["NSE", "BSE"])]));
    app.stop().await;
}
