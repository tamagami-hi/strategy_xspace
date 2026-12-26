use crate::app::{Auth, Reply, START, TestApp};
use crate::lot_refresh::audited;
use crate::mcp_access::state_of;
use crate::rate_import::{once_ended, rates_app, rates_case};
use reqwest::Method;
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_app::admin::to_do;
use ssp_app::auth::mcp::McpGate;
use ssp_app::clock::Clock;
use std::io::{self, Write};
use std::sync::{Arc, Mutex};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const SPLITS: &str = "/api/v1/admin/stock-splits";
const HOLIDAYS: &str = "/api/v1/admin/holidays";
const RATES: &str = "/api/v1/admin/risk-free-rates";
const CHARGES: &str = "/api/v1/admin/charges";
const LOOKED_AT: &str = "/api/v1/admin/charges/looked-at";
const A_SECOND_TO_DECEMBER: OffsetDateTime = datetime!(2026-11-30 23:59:59 +05:30);
const A_SECOND_TO_APRIL: OffsetDateTime = datetime!(2027-03-31 23:59:59 +05:30);
const A_SECOND_TO_OCTOBER: OffsetDateTime = datetime!(2027-09-30 23:59:59 +05:30);
const THURSDAY_EVENING: OffsetDateTime = datetime!(2026-12-10 18:00:00 +05:30);

pub async fn told(app: &TestApp, auth: &Auth) -> Vec<Value> {
    let me = app.call(Method::GET, "/api/v1/auth/me", auth, None).await;
    assert_eq!(me.status, 200, "{}", me.text);
    let listed = me.body["to_do"].as_array().cloned();
    listed.unwrap_or_else(|| panic!("nothing says what is to do: {}", me.text))
}

pub async fn of_kind(app: &TestApp, kind: &str) -> Vec<Value> {
    let every = told(app, &app.admin().await).await;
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

fn to_confirm(id: i64, symbol: &str, kind: Option<&str>) -> Value {
    json!({"kind": "split_to_confirm", "split": {"id": id, "symbol": symbol,
        "first_day": "2026-11-30", "new_shares": 2, "old_shares": 1, "kind": kind, "event": null}})
}

#[tokio::test]
async fn a_rights_issue_and_a_demerger_wait_as_what_they_are_beside_a_proposal() {
    let app = TestApp::start().await;
    let techm = proposed(&app.pool, "TECHM", None).await;
    sqlx::query(
        "insert into lot_sizes (underlying, instrument_kind, lot_size, first_expiry, source, note) \
         select unnest(array['VEDL', 'LT']), 'equity', 1, '2026-01-01', 'a test', ''",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    let mut waiting = Vec::new();
    for (symbol, event, factor, day) in [
        ("LT", "rights", "1.0888", "2026-12-22"),
        ("VEDL", "demerger", "2.6634", "2026-12-21"),
    ] {
        let row = json!({"symbol": symbol, "first_day": day, "event": event, "factor": factor,
            "source": "NSE circular"});
        let entered = sent(&app, Method::POST, SPLITS, Some(row)).await.body;
        assert_eq!(entered["event"], event);
        waiting.push(
            json!({"kind": "split_to_confirm", "split": {"id": entered["id"],
            "symbol": symbol, "first_day": day, "new_shares": entered["new_shares"],
            "old_shares": entered["old_shares"], "kind": "split", "event": event}}),
        );
    }
    waiting.push(to_confirm(techm, "TECHM", None));
    assert_eq!(of_kind(&app, "split_to_confirm").await, waiting);
    app.stop().await;
}

#[tokio::test]
async fn a_split_waits_for_the_admin_until_it_is_confirmed_or_removed() {
    let app = TestApp::start().await;
    let techm = proposed(&app.pool, "TECHM", None).await;
    let wipro = proposed(&app.pool, "WIPRO", Some("bonus")).await;
    let both = [
        to_confirm(techm, "TECHM", None),
        to_confirm(wipro, "WIPRO", Some("bonus")),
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
    let kinds: Vec<Value> = told(&app, &admin).await;
    let kinds: Vec<&str> = kinds
        .iter()
        .filter_map(|each| each["kind"].as_str())
        .collect();
    assert_eq!(
        kinds,
        ["split_to_confirm", "holidays_missing", "charges_to_check"]
    );
    assert_eq!(told(&app, &ben).await, [Value::Null; 0]);
    app.stop().await;
}

fn missing(year: i32, exchanges: &[(&str, i64, i64)]) -> Value {
    let named = |(name, held, year_before): &(&str, i64, i64)| json!({"exchange": name, "held": held, "year_before": year_before});
    let exchanges: Vec<Value> = exchanges.iter().map(named).collect();
    json!({"kind": "holidays_missing", "year": year, "exchanges": exchanges})
}

async fn holidays(pool: &PgPool, exchange: &str, year: i32, count: i32) {
    sqlx::query(
        "insert into exchange_holidays (date, exchange, description, source, entered_by, \
         entered_at) select make_date($2, 1, 1) + 7 * n, $1, 'a day', 'NSE', u.id, now() \
         from generate_series(1, $3) n, users u where u.username = 'admin'",
    )
    .bind(exchange)
    .bind(year)
    .bind(count)
    .execute(pool)
    .await
    .unwrap();
}

#[tokio::test]
async fn a_year_with_fewer_than_two_thirds_of_the_holidays_of_the_one_before_names_both_counts() {
    let app = TestApp::start_at(A_SECOND_TO_DECEMBER + Duration::seconds(1), &[]).await;
    let asked = |app| of_kind(app, "holidays_missing");
    for exchange in ["NSE", "BSE"] {
        holidays(&app.pool, exchange, 2026, 15).await;
    }
    holidays(&app.pool, "NSE", 2027, 1).await;
    let few = missing(2027, &[("NSE", 1, 15), ("BSE", 0, 15)]);
    assert_eq!(asked(&app).await, [few]);
    holidays(&app.pool, "BSE", 2027, 10).await;
    let nse = missing(2027, &[("NSE", 1, 15)]);
    assert_eq!(asked(&app).await, std::slice::from_ref(&nse));
    app.clock.advance(Duration::days(60));
    assert_eq!(asked(&app).await, [nse], "once that year has begun");
    app.stop().await;
}

async fn holiday(app: &TestApp, date: &str, exchange: &str) {
    let day = json!({"date": date, "exchange": exchange, "description": "a day", "source": "NSE"});
    sent(app, Method::POST, HOLIDAYS, Some(day)).await;
}

#[tokio::test]
async fn the_next_year_s_holidays_are_asked_for_from_december_and_this_year_s_at_any_time() {
    let app = TestApp::start_at(A_SECOND_TO_DECEMBER, &[]).await;
    let asked = |app| of_kind(app, "holidays_missing");
    assert_eq!(
        asked(&app).await,
        [missing(2026, &[("NSE", 0, 0), ("BSE", 0, 0)])]
    );
    holiday(&app, "2026-12-25", "NSE").await;
    assert_eq!(asked(&app).await, [missing(2026, &[("BSE", 0, 0)])]);
    holiday(&app, "2026-12-25", "BSE").await;
    assert_eq!(asked(&app).await, [Value::Null; 0]);
    app.clock.advance(Duration::seconds(1));
    assert_eq!(
        asked(&app).await,
        [missing(2027, &[("NSE", 0, 1), ("BSE", 0, 1)])]
    );
    holiday(&app, "2027-01-26", "BSE").await;
    assert_eq!(asked(&app).await, [missing(2027, &[("NSE", 0, 1)])]);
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

async fn an_import(pool: &PgPool, changes: &str) -> Uuid {
    let progress = json!({"files": {"changes": changes, "observations": null}});
    sqlx::query_scalar(
        "insert into jobs (id, kind, target, status, progress, created_at, finished_at) values \
         (gen_random_uuid(), 'rate_import', '{}', 'done', $1, now(), now()) returning id",
    )
    .bind(progress)
    .fetch_one(pool)
    .await
    .unwrap()
}

#[derive(Clone, Default)]
struct Said(Arc<Mutex<Vec<u8>>>);

impl Write for Said {
    fn write(&mut self, line: &[u8]) -> io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(line);
        Ok(line.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[tokio::test]
async fn an_import_that_can_no_longer_be_read_is_said_once_and_never_keeps_the_admin_out() {
    let app = TestApp::start().await;
    an_import(&app.pool, "torn").await;
    assert_eq!(of_kind(&app, "rate_change_undated").await, [Value::Null; 0]);
    let (state, said) = (state_of(&app, McpGate::Closed), Said::default());
    let writer = said.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(move || writer.clone())
        .finish();
    let listening = tracing::subscriber::set_default(subscriber);
    for _ in 0..3 {
        to_do::to_do(&state).await.unwrap();
    }
    drop(listening);
    let said = String::from_utf8(said.0.lock().unwrap().clone()).unwrap();
    assert_eq!(said.matches("not told").count(), 1, "{said}");
    app.stop().await;
}

#[tokio::test]
async fn an_import_is_read_once_until_another_ends_or_a_rate_changes() {
    let app = TestApp::start().await;
    let undated = std::fs::read_to_string(rates_case("undated").path().join("changes.json"));
    let import = an_import(&app.pool, &undated.unwrap()).await;
    assert_eq!(of_kind(&app, "rate_change_undated").await.len(), 1);
    sqlx::query(
        "update jobs set progress = jsonb_set(progress, '{files,changes}', '\"[]\"') where id = $1",
    )
    .bind(import)
    .execute(&app.pool)
    .await
    .unwrap();
    let kept = of_kind(&app, "rate_change_undated").await;
    assert_eq!(kept.len(), 1, "the import is not read again");
    an_import(&app.pool, "[]").await;
    assert_eq!(of_kind(&app, "rate_change_undated").await, [Value::Null; 0]);
    app.stop().await;
}

const BOTH: [&str; 2] = ["NSE", "BSE"];

fn charges_of(from: &str, to: &str, exchanges: &[&str]) -> Value {
    json!({"kind": "charges_to_check", "from": from, "to": to, "exchanges": exchanges})
}

#[tokio::test]
async fn the_charges_are_to_be_looked_at_from_a_week_before_they_usually_change_to_45_days_after() {
    let windows = [
        (
            A_SECOND_TO_APRIL,
            charges_of("2027-04-01", "2027-05-16", &BOTH),
        ),
        (
            A_SECOND_TO_OCTOBER,
            charges_of("2027-10-01", "2027-11-15", &BOTH),
        ),
    ];
    for (before, told) in windows {
        let app = TestApp::start_at(before - Duration::days(7), &[]).await;
        let asked = |app| of_kind(app, "charges_to_check");
        assert_eq!(
            asked(&app).await,
            [Value::Null; 0],
            "a week and more before"
        );
        app.clock.advance(Duration::seconds(1));
        assert_eq!(asked(&app).await, std::slice::from_ref(&told));
        app.clock.advance(Duration::days(53) - Duration::seconds(1));
        assert_eq!(asked(&app).await, [told], "the last of the days");
        app.clock.advance(Duration::seconds(1));
        assert_eq!(asked(&app).await, [Value::Null; 0], "46 days after");
        app.stop().await;
    }
}

#[tokio::test]
async fn an_exchange_is_done_by_a_charge_that_starts_within_the_45_days_and_the_other_is_not() {
    let app = TestApp::start_at(A_SECOND_TO_APRIL - Duration::days(2), &[]).await;
    let row = |exchange: &str, from: &str| {
        json!({"exchange": exchange, "instrument_kind": "stock_future", "component": "clearing",
            "side": "both", "basis": "turnover", "rate_pct": "0.0001", "effective_from": from})
    };
    let asked = |app| of_kind(app, "charges_to_check");
    for outside in ["2027-03-31", "2027-05-17"] {
        sent(&app, Method::POST, CHARGES, Some(row("BSE", outside))).await;
        let both = charges_of("2027-04-01", "2027-05-16", &BOTH);
        assert_eq!(asked(&app).await, [both], "{outside}");
    }
    sent(&app, Method::POST, CHARGES, Some(row("BSE", "2027-05-16"))).await;
    let nse = charges_of("2027-04-01", "2027-05-16", &["NSE"]);
    assert_eq!(asked(&app).await, [nse]);
    sent(&app, Method::POST, CHARGES, Some(row("NSE", "2027-04-01"))).await;
    assert_eq!(asked(&app).await, [Value::Null; 0]);
    app.stop().await;
}

async fn looked_at(app: &TestApp, auth: &Auth, exchange: &str, from: &str) -> Reply {
    let body = json!({"exchange": exchange, "from": from});
    app.call(Method::POST, LOOKED_AT, auth, Some(body)).await
}

#[tokio::test]
async fn charges_that_did_not_change_are_said_so_by_exchange_until_the_next_time() {
    let app = TestApp::start_at(A_SECOND_TO_APRIL, &[]).await;
    let asked = |app| of_kind(app, "charges_to_check");
    let admin = app.admin().await;
    let ben = app.user(&admin, "ben").await;
    let april = "2027-04-01";
    assert_eq!(looked_at(&app, &ben, "NSE", april).await.status, 403);
    let done = looked_at(&app, &admin, "NSE", april).await;
    assert_eq!(done.status, 204, "{}", done.text);
    let left = charges_of(april, "2027-05-16", &["BSE"]);
    assert_eq!(asked(&app).await, [left]);
    for (exchange, from) in [("NSE", april), ("BSE", "2026-10-01"), ("MCX", april)] {
        let refused = looked_at(&app, &admin, exchange, from).await;
        assert_eq!(refused.status, 409, "{exchange} {from}: {}", refused.text);
    }
    assert_eq!(looked_at(&app, &admin, "BSE", april).await.status, 204);
    assert_eq!(asked(&app).await, [Value::Null; 0]);
    let kept: Vec<(Value, String, OffsetDateTime)> = sqlx::query_as(
        "select s.value, u.username, s.updated_at from settings s join users u \
         on u.id = s.updated_by where s.key like 'charges_looked_at:%'",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    let once = (json!(april), "admin".to_string(), app.clock.now());
    assert_eq!(kept, [once.clone(), once]);
    let detail = |exchange| json!({"exchange": exchange, "from": april, "to": "2027-05-16"});
    let audited = audited(&app, "charges_looked_at").await;
    assert_eq!(audited, [detail("NSE"), detail("BSE")]);
    app.clock.advance(Duration::days(180));
    let october = charges_of("2027-10-01", "2027-11-15", &BOTH);
    assert_eq!(asked(&app).await, [october]);
    let admin = app.admin().await;
    let again = looked_at(&app, &admin, "NSE", "2027-10-01").await;
    assert_eq!(again.status, 204, "{}", again.text);
    app.stop().await;
}

#[tokio::test]
async fn what_is_to_do_stands_beside_the_reminders_and_changes_none() {
    let app = TestApp::start_at(START, &[]).await;
    let admin = app.admin().await;
    let me = app.call(Method::GET, "/api/v1/auth/me", &admin, None).await;
    let stale = json!([{"kind": "risk_free_rate_stale", "last_entered_ts": null,
        "last_fetched_ts": null, "in_force": null}]);
    assert_eq!(me.body["reminders"], stale);
    let to_do = [
        missing(2026, &[("NSE", 0, 0), ("BSE", 0, 0)]),
        charges_of("2026-10-01", "2026-11-15", &BOTH),
    ];
    assert_eq!(me.body["to_do"], json!(to_do));
    app.stop().await;
}
