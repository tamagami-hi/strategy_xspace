use crate::app::{Auth, Reply, TestApp};
use crate::archive::{archive_copy, fixtures, write_day};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::db::tables;
use ssp_app::jobs::queue::{self, Kind};
use ssp_core::calendar::days::index_days;
use ssp_core::catalogue::build::{Inputs, Query, build_catalogue};
use ssp_core::registry::log::read_log;
use std::time::Duration as Wait;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const UNDERLYINGS: &str = "/api/v1/market/underlyings";
const FRIDAY_10: OffsetDateTime = datetime!(2026-10-30 10:00 +05:30);

async fn ask(app: &TestApp, auth: &Auth, query: &str) -> Reply {
    let path = format!("{UNDERLYINGS}{query}");
    app.call(Method::GET, &path, auth, None).await
}

fn entry<'a>(reply: &'a Reply, name: &str) -> &'a Value {
    let underlyings = reply.body["underlyings"].as_array().unwrap();
    underlyings
        .iter()
        .find(|entry| entry["name"] == name)
        .unwrap()
}

fn options(entry: &Value) -> &Value {
    let instruments = entry["instruments"].as_array().unwrap();
    instruments
        .iter()
        .find(|item| item["instrument"] == "options")
        .unwrap()
}

fn codes(reasons: &Value) -> Vec<&str> {
    let reasons = reasons.as_array().unwrap();
    reasons
        .iter()
        .map(|reason| reason["code"].as_str().unwrap())
        .collect()
}

fn option_codes<'a>(reply: &'a Reply, name: &str) -> Vec<&'a str> {
    codes(&options(entry(reply, name))["reasons"])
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
        let done: i64 = sqlx::query_scalar(
            "select count(*) from jobs where kind = 'registry_check' and status = 'done'",
        )
        .fetch_one(&app.pool)
        .await
        .unwrap();
        if open == 0 && done > 0 {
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

#[tokio::test]
async fn the_route_answers_the_catalogue_of_the_archive_the_registry_and_the_admin_rows() {
    let archive = fixtures();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap()))]).await;
    let admin = app.admin().await;
    let user = app.user(&admin, "teammate").await;
    registered(&app).await;
    let reply = ask(&app, &user, "").await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let names: Vec<&str> = reply.body["underlyings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entry| entry["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["BANKNIFTY", "INDIAVIX", "NIFTY"]);
    let nifty = entry(&reply, "NIFTY");
    assert_eq!(
        (
            nifty["exchange"].as_str(),
            nifty["derivatives_segment"].as_str()
        ),
        (Some("NSE"), Some("NFO"))
    );
    assert_eq!(nifty["unregistered_days"], json!([]));
    assert_eq!(options(nifty)["days"], 4);
    let vix = &entry(&reply, "INDIAVIX")["reasons"][0]["code"];
    assert_eq!(vix, "no_tradable_instrument");
    let log = std::fs::read(app.data_path().join("registry/registry.v1.log")).unwrap();
    let registry = read_log(&log).registry;
    let days = index_days(&archive).unwrap();
    let lot_sizes = tables::lot_sizes(&app.pool).await.unwrap();
    let charges = tables::charges(&app.pool).await.unwrap();
    let sessions = tables::sessions(&app.pool).await.unwrap();
    let inputs = Inputs {
        days: &days,
        registry: &registry,
        lot_sizes: &lot_sizes,
        charges: &charges,
        sessions: &sessions,
    };
    let built = (app.clock.now().unix_timestamp() * 1000) as u64;
    let expected = build_catalogue(&inputs, &Query::default(), built);
    assert_eq!(reply.body, serde_json::to_value(expected).unwrap());
    app.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_the_catalogue_is_built_at_start_and_again_after_registry_check() {
    let archive = fixtures();
    let root = archive.to_str().unwrap();
    let app = TestApp::start_held(FRIDAY_10, &[("SSP_ARCHIVE_DIR", Some(root))]).await;
    let admin = app.admin().await;
    let before = ask(&app, &admin, "").await;
    assert_eq!(before.status, 200, "{}", before.text);
    let unregistered = &entry(&before, "NIFTY")["unregistered_days"];
    assert_eq!(unregistered.as_array().unwrap().len(), 4, "{unregistered}");
    assert_eq!(before.body["as_of_ts"], FRIDAY_10.unix_timestamp() * 1000);
    app.clock.advance(Duration::hours(6));
    registered(&app).await;
    let session = app.admin().await;
    let after = ask(&app, &session, "").await;
    assert_eq!(entry(&after, "NIFTY")["unregistered_days"], json!([]));
    assert_eq!(
        after.body["as_of_ts"],
        (FRIDAY_10 + Duration::hours(6)).unix_timestamp() * 1000
    );
    app.stop().await;
}

#[tokio::test]
async fn a_range_narrows_the_catalogue_and_a_bad_range_is_refused() {
    let archive = fixtures();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap()))]).await;
    let admin = app.admin().await;
    registered(&app).await;
    let one_day = ask(&app, &admin, "?from=2026-09-01&to=2026-09-01").await;
    assert_eq!(
        one_day.body["range"],
        json!({"from": "2026-09-01", "to": "2026-09-01"})
    );
    assert_eq!(options(entry(&one_day, "NIFTY"))["days"], 1);
    let untrusted = ask(&app, &admin, "?include_untrusted_days=true").await;
    assert_eq!(untrusted.body["include_untrusted_days"], true);
    for query in ["?from=2026-09-02&to=2026-09-01", "?from=yesterday"] {
        let refused = ask(&app, &admin, query).await;
        assert_eq!(refused.status, 400, "{query}");
        assert_eq!(
            refused.body["error"]["details"][0]["path"], "from",
            "{query}"
        );
    }
    app.stop().await;
}

#[tokio::test]
async fn the_route_answers_each_reason_of_the_catalogue() {
    let archive = archive_copy();
    for date in ["2026-10-28", "2026-10-29"] {
        write_day(archive.path(), "NIFTYNXT50", date, "2026-10-29", &[]);
    }
    let root = archive.path().to_str().unwrap();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(root))]).await;
    let admin = app.admin().await;
    registered(&app).await;
    let all = ask(&app, &admin, "").await;
    assert_eq!(
        codes(&entry(&all, "NIFTYNXT50")["reasons"]),
        ["unclassified"]
    );
    assert_eq!(option_codes(&all, "NIFTYNXT50"), ["unclassified"]);
    let vix = codes(&entry(&all, "INDIAVIX")["reasons"]);
    assert_eq!(vix, ["no_tradable_instrument"]);
    assert_eq!(option_codes(&all, "NIFTY"), Vec::<&str>::new());
    let no_day = ask(&app, &admin, "?from=2026-10-29&to=2026-10-29").await;
    assert_eq!(option_codes(&no_day, "BANKNIFTY"), ["no_days"]);
    let untrusted = ask(&app, &admin, "?from=2026-08-27&to=2026-08-31").await;
    assert_eq!(option_codes(&untrusted, "NIFTY"), ["no_trusted_days"]);
    for change in [
        "delete from lot_sizes where underlying = 'NIFTY' and instrument_kind = 'index_option'",
        "update charge_rates set effective_from = effective_from + 730 where exchange = 'NSE' \
         and instrument_kind = 'index_option' and component = 'ipft'",
        "update market_sessions set effective_from = effective_from + 730 \
         where exchange = 'NSE' and segment = 'fo'",
    ] {
        sqlx::query(change).execute(&app.pool).await.unwrap();
    }
    let mut connection = app.pool.acquire().await.unwrap();
    let now = app.clock.now();
    queue::enqueue(&mut connection, None, Kind::RegistryCheck, &json!({}), now)
        .await
        .unwrap();
    drop(connection);
    registered(&app).await;
    let rows = ask(&app, &admin, "?from=2026-09-01&to=2026-10-29").await;
    let nifty = option_codes(&rows, "NIFTY");
    assert_eq!(nifty, ["no_lot_size", "no_charge_rate", "no_session"]);
    let banknifty = option_codes(&rows, "BANKNIFTY");
    assert_eq!(banknifty, ["no_charge_rate", "no_session"]);
    app.stop().await;
}

#[tokio::test]
async fn without_an_archive_the_catalogue_is_unconfigured() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let reply = ask(&app, &admin, "").await;
    assert_eq!(
        (reply.status, reply.body["error"]["code"].as_str()),
        (422, Some("unconfigured"))
    );
    app.stop().await;
}
