use crate::app::{Auth, Reply, TestApp};
use crate::market_candle_days::{CandleApp, candle_app, candle_root, fixtures};
use crate::replays::candles::open_candles;
use crate::replays::scans_seen;
use reqwest::Method;
use serde_json::{Value, json};

const UNDERLYINGS: &str = "/api/v1/market/underlyings";

async fn get(app: &TestApp, auth: &Auth, path: &str) -> Reply {
    let reply = app.call(Method::GET, path, auth, None).await;
    assert_eq!(reply.status, 200, "{path}: {}", reply.text);
    reply
}

fn entry<'a>(catalogue: &'a Value, name: &str) -> &'a Value {
    let listed = catalogue["underlyings"].as_array().unwrap();
    let found = listed.iter().find(|entry| entry["name"] == name);
    found.unwrap_or_else(|| panic!("{name} is not listed: {catalogue}"))
}

fn day<'a>(days: &'a Value, date: &str) -> &'a Value {
    let listed = days["days"].as_array().unwrap();
    let found = listed.iter().find(|day| day["date"] == date);
    found.unwrap_or_else(|| panic!("{date} is not listed: {days}"))
}

async fn nifty_only_app() -> CandleApp {
    nifty_app_over(&candle_root()).await
}

async fn nifty_app_over(candles: &std::path::Path) -> CandleApp {
    let archive = tempfile::tempdir().unwrap();
    let relative = "INDICES/NIFTY/2026-10-29.bin.zst";
    let path = archive.path().join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::copy(fixtures().join("archive").join(relative), path).unwrap();
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.path().to_str()),
        ("SSP_CANDLES_DIR", candles.to_str()),
    ];
    let app = TestApp::start_with(&changes).await;
    scans_seen(&app).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    CandleApp::holding(app, ann, archive)
}

#[tokio::test]
async fn the_catalogue_names_each_underlying_s_sources() {
    let held = candle_app(Some(&candle_root())).await;
    let catalogue = get(&held.app, &held.ann, UNDERLYINGS).await.body;
    assert_eq!(
        entry(&catalogue, "NIFTY")["sources"],
        json!(["seconds", "minutes"])
    );
    assert_eq!(
        entry(&catalogue, "SENSEX")["sources"],
        json!(["seconds", "minutes"])
    );
    assert_eq!(entry(&catalogue, "INDIAVIX")["sources"], json!(["seconds"]));
    let read = ["NIFTY", "INDIAVIX"].map(|name| &entry(&catalogue, name)["minute_instruments"]);
    assert_eq!(read, [&json!(["options"]), &json!([])], "{catalogue}");
    let ranged = format!("{UNDERLYINGS}?from=2026-10-01&to=2026-10-31");
    let ranged = get(&held.app, &held.ann, &ranged).await.body;
    assert_eq!(
        entry(&ranged, "SENSEX")["sources"],
        json!(["seconds"]),
        "{ranged}"
    );
    held.app.stop().await;
}

#[tokio::test]
async fn an_underlying_only_the_candle_files_hold_is_listed_and_opens() {
    let held = nifty_only_app().await;
    let catalogue = get(&held.app, &held.ann, UNDERLYINGS).await.body;
    let sensex = entry(&catalogue, "SENSEX");
    assert_eq!(sensex["sources"], json!(["minutes"]), "{sensex}");
    assert_eq!(sensex["kind"], "index");
    assert_eq!(sensex["exchange"], "BSE");
    assert_eq!(sensex["instruments"], json!([]));
    assert_eq!(sensex["minute_instruments"], json!(["options"]), "{sensex}");
    assert_eq!(sensex["backtestable"], false);
    assert_eq!(sensex["reasons"][0]["code"], "minutes_only", "{sensex}");
    assert_eq!(
        entry(&catalogue, "NIFTY")["sources"],
        json!(["seconds", "minutes"])
    );
    let days = "/api/v1/market/candle-days?source=index:SENSEX";
    let days = get(&held.app, &held.ann, days).await.body;
    assert_eq!(days["reason"], Value::Null, "{days}");
    assert_eq!(day(&days, "2024-03-28")["seconds"], false, "{days}");
    let seconds = "/api/v1/market/days?source=index:SENSEX";
    let seconds = get(&held.app, &held.ann, seconds).await.body;
    assert_eq!(seconds["days"], json!([]), "{seconds}");
    let only = seconds["minute_days"].as_array().unwrap();
    assert!(only.contains(&json!("2024-03-28")), "{seconds}");
    let opened = open_candles(&held, "2024-03-28", "SENSEX").await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    held.app.stop().await;
}

#[tokio::test]
async fn a_day_both_sources_hold_names_both() {
    let held = candle_app(Some(&candle_root())).await;
    let candle = "/api/v1/market/candle-days?source=index:NIFTY";
    let candle = get(&held.app, &held.ann, candle).await.body;
    assert_eq!(day(&candle, "2026-10-29")["seconds"], true, "{candle}");
    assert_eq!(day(&candle, "2018-03-01")["seconds"], false, "{candle}");
    let seconds = "/api/v1/market/days?source=index:NIFTY";
    let seconds = get(&held.app, &held.ann, seconds).await.body;
    assert_eq!(day(&seconds, "2026-10-29")["minutes"], true, "{seconds}");
    let sensex = "/api/v1/market/days?source=index:SENSEX";
    let sensex = get(&held.app, &held.ann, sensex).await.body;
    assert_eq!(day(&sensex, "2026-10-29")["minutes"], false, "{sensex}");
    let matrix = "/api/v1/market/days?source=stocks";
    let matrix = get(&held.app, &held.ann, matrix).await.body;
    assert_eq!(
        day(&matrix, "2026-10-29")["minutes"],
        Value::Null,
        "{matrix}"
    );
    assert_eq!(matrix["minute_days"], Value::Null, "{matrix}");
    let only_minutes = json!(["2018-03-01", "2018-03-02"]);
    assert_eq!(seconds["minute_days"], only_minutes, "{seconds}");
    held.app.stop().await;
}

#[tokio::test]
async fn without_a_candle_folder_every_source_is_seconds() {
    let held = candle_app(None).await;
    let catalogue = get(&held.app, &held.ann, UNDERLYINGS).await.body;
    assert_eq!(entry(&catalogue, "NIFTY")["sources"], json!(["seconds"]));
    assert_eq!(entry(&catalogue, "SENSEX")["sources"], json!(["seconds"]));
    assert_eq!(entry(&catalogue, "NIFTY")["minute_instruments"], json!([]));
    let seconds = "/api/v1/market/days?source=index:NIFTY";
    let seconds = get(&held.app, &held.ann, seconds).await.body;
    assert_eq!(day(&seconds, "2026-10-29")["minutes"], false, "{seconds}");
    assert_eq!(seconds["minute_days"], json!([]), "{seconds}");
    assert_eq!(seconds["minutes_unreadable"], json!([]), "{seconds}");
    held.app.stop().await;
}

#[tokio::test]
async fn the_days_answer_names_the_days_only_the_minutes_hold() {
    let held = nifty_app_over(&fixtures().join("candles/RUN")).await;
    let days = "/api/v1/market/days?source=index:NIFTY";
    let days = get(&held.app, &held.ann, days).await.body;
    let only_minutes = [
        "2026-07-27",
        "2026-07-28",
        "2026-07-29",
        "2026-07-30",
        "2026-07-31",
    ];
    assert_eq!(days["minute_days"], json!(only_minutes), "{days}");
    assert_eq!(days["minutes_unreadable"], json!([]), "{days}");
    assert_eq!(day(&days, "2026-10-29")["minutes"], false, "{days}");
    held.app.stop().await;
}
