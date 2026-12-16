use crate::app::{Auth, Reply, TestApp};
use crate::archive::fixtures;
use crate::lot_refresh::served;
use axum::http::StatusCode;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::queue::{self, Kind};
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::time::Duration as Wait;
use time::Duration;
use time::macros::datetime;

pub(crate) const MARKET: &str = "/api/v1/admin/market";
pub(crate) const CHECK: &str = "/api/v1/admin/market/registry-check";
const RATES: &str = "/api/v1/admin/risk-free-rates";

pub(crate) async fn with_archive() -> TestApp {
    let archive = fixtures();
    TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap()))]).await
}

pub(crate) async fn settled(app: &TestApp) {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(20);
    while queue::has_pending(&app.pool, Kind::MarketScan)
        .await
        .unwrap()
    {
        assert!(tokio::time::Instant::now() < deadline, "market_scan ran on");
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
    tokio::time::sleep(Wait::from_millis(100)).await;
}

pub(crate) async fn page(app: &TestApp, admin: &Auth) -> Value {
    let reply = app.call(Method::GET, MARKET, admin, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body
}

fn examples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples")
}

fn days_in(folder: &Path) -> usize {
    let names = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".bin.zst") && !name.starts_with('.'))
        .map(|name| name[..10].to_string());
    names.collect::<BTreeSet<_>>().len()
}

fn source<'a>(body: &'a Value, name: &str) -> &'a Value {
    let sources = body["archive"]["sources"].as_array().unwrap();
    let found = sources.iter().find(|row| row["source"] == name);
    found.unwrap_or_else(|| panic!("no {name} in {body}"))
}

#[tokio::test]
async fn the_page_counts_the_registry_and_each_source_s_days_from_the_archive() {
    let app = with_archive().await;
    let admin = app.admin().await;
    settled(&app).await;
    let body = page(&app, &admin).await;
    let archive = fixtures();
    for (name, folder) in [
        ("INDICES/NIFTY", archive.join("INDICES/NIFTY")),
        ("INDICES/BANKNIFTY", archive.join("INDICES/BANKNIFTY")),
    ] {
        let days = days_in(&folder);
        let row = source(&body, name);
        assert_eq!(row["days"], days, "{name}");
        assert_eq!(row["registered"], days, "{name}");
        assert!(row["first_date"].is_string() && row["last_date"].is_string());
    }
    assert!(body["registry"]["ids"].as_u64().unwrap() > 0);
    assert_eq!(body["registry"]["last_check"]["status"], "done");
    assert!(body["registry"]["last_check"]["finished_ts"].is_i64());
    assert_eq!(body["candles"], json!({"available": false}));
    app.stop().await;
}

#[tokio::test]
async fn the_matrices_are_sources_beside_the_chains() {
    let archive = examples().join("matrix-runs/regular");
    let root = archive.to_str().unwrap();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(root))]).await;
    let admin = app.admin().await;
    settled(&app).await;
    let body = page(&app, &admin).await;
    for name in ["INDICES_FnO", "STOCKS"] {
        let days = days_in(&archive.join(name));
        assert!(days > 0);
        assert_eq!(source(&body, name)["days"], days, "{name}");
    }
    app.stop().await;
}

#[tokio::test]
async fn without_an_archive_or_any_row_nothing_is_invented() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let body = page(&app, &admin).await;
    assert!(body["archive"].is_null());
    assert!(body["registry"].is_null());
    assert!(body["risk_free_rate"].is_null());
    assert_eq!(
        body["lot_refresh"],
        json!({"configured": false, "last": null})
    );
    app.stop().await;
}

#[tokio::test]
async fn the_newest_rate_is_shown_with_its_age_in_whole_days() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    for (from, rate) in [("2026-01-01", "5.25"), ("2026-06-01", "5.50")] {
        let body = json!({"effective_from": from, "rate_pct": rate, "note": "RBI"});
        let added = app.call(Method::POST, RATES, &admin, Some(body)).await;
        assert_eq!(added.status, 201, "{}", added.text);
    }
    app.clock.advance(Duration::hours(73));
    let rate = page(&app, &admin).await["risk_free_rate"].clone();
    assert_eq!(rate["effective_from"], "2026-06-01");
    assert_eq!(rate["rate_ppb"], 55_000_000);
    assert_eq!(rate["age_days"], 3);
    app.stop().await;
}

#[tokio::test]
async fn the_page_shows_the_last_lot_refresh_and_why_it_failed() {
    let url = served(StatusCode::SERVICE_UNAVAILABLE, "try later").await;
    let archive = fixtures();
    let changes = [
        ("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap())),
        ("SSP_LOT_MASTER_URL", Some(url.as_str())),
    ];
    let nine = datetime!(2026-10-30 09:00:00 +05:30);
    let app = TestApp::start_at(nine, &changes).await;
    let admin = app.admin().await;
    let deadline = tokio::time::Instant::now() + Wait::from_secs(20);
    let refresh = loop {
        let refresh = page(&app, &admin).await["lot_refresh"].clone();
        if !refresh["last"].is_null() {
            break refresh;
        }
        assert!(tokio::time::Instant::now() < deadline, "no refresh ended");
        tokio::time::sleep(Wait::from_millis(20)).await;
    };
    assert_eq!(refresh["configured"], true);
    assert_eq!(refresh["last"]["status"], "failed");
    assert!(refresh["last"]["error"].as_str().unwrap().contains("503"));
    assert!(refresh["last"]["finished_ts"].is_i64());
    app.stop().await;
}

#[tokio::test]
async fn a_requested_check_queues_a_market_scan_is_audited_and_shows_on_the_page() {
    let app = with_archive().await;
    let admin = app.admin().await;
    settled(&app).await;
    let asked: Reply = app.call(Method::POST, CHECK, &admin, None).await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    let job = asked.body["job_id"].as_str().unwrap().to_string();
    settled(&app).await;
    let (kind, target): (String, Value) =
        sqlx::query_as("select kind, target from jobs where id = $1::uuid")
            .bind(&job)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!((kind.as_str(), target), ("market_scan", json!({})));
    let body = page(&app, &admin).await;
    assert_eq!(body["registry"]["last_check"]["status"], "done", "{body}");
    let fields: Vec<&String> = body["registry"].as_object().unwrap().keys().collect();
    assert_eq!(fields, ["ids", "last_check"], "{body}");
    let audited: i64 = sqlx::query_scalar(
        "select count(*) from audit_events where action = 'registry_check_requested'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(audited, 1);
    app.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_a_check_asked_during_the_session_waits_for_the_close() {
    let archive = fixtures();
    let changes = [("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap()))];
    let morning = datetime!(2026-10-30 11:00:00 +05:30);
    let app = TestApp::start_held(morning, &changes).await;
    let admin = app.admin().await;
    let asked = app.call(Method::POST, CHECK, &admin, None).await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    let job = asked.body["job_id"].as_str().unwrap().to_string();
    tokio::time::sleep(Wait::from_millis(200)).await;
    let queued: i64 = sqlx::query_scalar(
        "select count(*) from jobs where id = $1::uuid and kind = 'market_scan' \
         and status = 'queued'",
    )
    .bind(&job)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(queued, 1);
    app.stop().await;
}

#[tokio::test]
async fn a_check_needs_an_archive() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let refused = app.call(Method::POST, CHECK, &admin, None).await;
    assert_eq!(refused.status, 422, "{}", refused.text);
    assert_eq!(refused.body["error"]["code"], "unconfigured");
    app.stop().await;
}

#[tokio::test]
async fn only_the_admin_reads_the_page_or_asks_for_a_check() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let user = app.user(&admin, "ann").await;
    for (method, path) in [(Method::GET, MARKET), (Method::POST, CHECK)] {
        let refused = app.call(method, path, &user, None).await;
        assert_eq!(refused.status, 403, "{}", refused.text);
    }
    app.stop().await;
}

#[tokio::test]
async fn the_withdrawn_list_is_retired_and_its_route_answers_not_found() {
    let app = with_archive().await;
    let admin = app.admin().await;
    let body = json!({"sources": []});
    let route = "/api/v1/admin/market/withdrawn";
    let gone = app.call(Method::POST, route, &admin, Some(body)).await;
    assert_eq!(gone.status, StatusCode::NOT_FOUND, "{}", gone.text);
    app.stop().await;
}
