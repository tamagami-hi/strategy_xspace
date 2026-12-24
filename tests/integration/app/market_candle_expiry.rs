use crate::app::TestApp;
use crate::market_candle_days::{CandleApp, candle_app, candle_archive, candle_root, fixtures};
use crate::market_stock_minutes::read_lists;
use crate::replays::scans_seen;
use reqwest::Method;
use serde_json::{Value, json};
use std::path::Path;

const CANDLE_DAYS: &str = "/api/v1/market/candle-days";
const MARKET_DAYS: &str = "/api/v1/market/days";

async fn read(held: &CandleApp, route: &str, source: &str) -> Value {
    let path = format!("{route}?source={source}");
    let reply = held.app.call(Method::GET, &path, &held.ann, None).await;
    assert_eq!(reply.status, 200, "{source}: {}", reply.text);
    reply.body
}

async fn days_of(held: &CandleApp, source: &str) -> Value {
    read(held, CANDLE_DAYS, source).await
}

fn with_a_refused_chain() -> tempfile::TempDir {
    let copy = tempfile::tempdir().unwrap();
    crate::archive::copy_tree(&fixtures().join("candles/RUN"), copy.path());
    let refused = copy
        .path()
        .join("1MIN/CHAIN/NSE/NIFTY/2026/2026-07-30.bin.zst");
    std::fs::write(&refused, b"not a candle file").unwrap();
    copy
}

fn day<'a>(answer: &'a Value, date: &str) -> &'a Value {
    let days = answer["days"].as_array().expect("days");
    let found = days.iter().find(|each| each["date"] == date);
    found.unwrap_or_else(|| panic!("{date} is listed: {answer}"))
}

fn copied(from: &Path, to: &Path, relative: &str) {
    let target = to.join(relative);
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::copy(from.join(relative), target).unwrap();
}

#[tokio::test]
async fn an_index_chain_day_names_the_expiry_its_header_holds_and_a_day_without_one_names_none() {
    let copy = with_a_refused_chain();
    let held = candle_app(Some(copy.path())).await;
    let nifty = days_of(&held, "index:NIFTY").await;
    assert_eq!(day(&nifty, "2026-07-28")["expiry"], "2026-07-28", "{nifty}");
    assert_eq!(day(&nifty, "2026-07-27")["expiry"], "2026-07-28", "{nifty}");
    assert_eq!(day(&nifty, "2026-07-29")["expiry"], "2026-08-04", "{nifty}");
    let unread = day(&nifty, "2026-07-30");
    assert_eq!(unread["chain"], true, "{nifty}");
    assert!(unread.get("expiry").is_none(), "{nifty}");
    held.app.stop().await;
}

#[tokio::test]
async fn a_spot_only_index_day_names_no_expiry_and_sensex_names_its_own() {
    let held = candle_app(Some(&candle_root())).await;
    let nifty = days_of(&held, "index:NIFTY").await;
    let spot_only = day(&nifty, "2018-03-01");
    assert_eq!(spot_only["chain"], false, "{nifty}");
    assert!(spot_only.get("expiry").is_none(), "{nifty}");
    assert_eq!(day(&nifty, "2026-10-29")["expiry"], "2026-11-03", "{nifty}");
    let sensex = days_of(&held, "index:SENSEX").await;
    assert_eq!(
        day(&sensex, "2024-03-28")["expiry"],
        "2024-04-05",
        "{sensex}"
    );
    held.app.stop().await;
}

#[tokio::test]
async fn a_stock_chain_day_names_its_own_monthly_expiry_and_an_equity_day_none() {
    let copy = tempfile::tempdir().unwrap();
    crate::archive::copy_tree(&candle_root(), copy.path());
    let sids = fixtures().join("candles/SIDS");
    copied(
        &sids,
        copy.path(),
        "1MIN/CHAIN/NSE/M_M/2026/2026-10-29.bin.zst",
    );
    let held = candle_app(Some(copy.path())).await;
    read_lists(&held).await;
    let mm = days_of(&held, "stock:M%26M").await;
    let chain = day(&mm, "2026-10-29");
    assert_eq!(chain["chain"], true, "{mm}");
    assert_eq!(chain["expiry"], "2026-11-24", "{mm}");
    assert!(day(&mm, "2024-03-28").get("expiry").is_none(), "{mm}");
    held.app.stop().await;
}

#[tokio::test]
async fn the_days_answer_names_the_expiry_of_each_day_only_the_minutes_hold() {
    let copy = with_a_refused_chain();
    let held = candle_app(Some(copy.path())).await;
    let nifty = read(&held, MARKET_DAYS, "index:NIFTY").await;
    let expiries = json!({
        "2026-07-27": "2026-07-28",
        "2026-07-28": "2026-07-28",
        "2026-07-29": "2026-08-04",
        "2026-07-31": "2026-08-04",
    });
    assert_eq!(nifty["minute_expiries"], expiries, "{nifty}");
    assert_eq!(day(&nifty, "2026-10-29")["expiry"], "2026-11-03", "{nifty}");
    let again = read(&held, MARKET_DAYS, "index:NIFTY").await;
    assert_eq!(again["minute_expiries"], expiries, "{again}");
    let matrix = read(&held, MARKET_DAYS, "stocks").await;
    assert_eq!(matrix["minute_expiries"], Value::Null, "{matrix}");
    held.app.stop().await;
}

async fn app_keeping(candles: &Path, data: &Path) -> CandleApp {
    let archive = candle_archive();
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.path().to_str()),
        ("SSP_CANDLES_DIR", candles.to_str()),
        ("SSP_APP_DATA_DIR", data.to_str()),
    ];
    let app = TestApp::start_with(&changes).await;
    scans_seen(&app).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    CandleApp::holding(app, ann, archive)
}

fn made_unreadable(file: &Path) {
    let found = std::fs::metadata(file).unwrap();
    let garbage = vec![b'x'; usize::try_from(found.len()).unwrap()];
    std::fs::write(file, garbage).unwrap();
    let file = std::fs::File::options().write(true).open(file).unwrap();
    file.set_modified(found.modified().unwrap()).unwrap();
}

#[tokio::test]
async fn a_second_start_names_the_expiries_without_opening_an_unchanged_chain_file() {
    let copy = with_a_refused_chain();
    let data = tempfile::tempdir().unwrap();
    let held = app_keeping(copy.path(), data.path()).await;
    let nifty = read(&held, MARKET_DAYS, "index:NIFTY").await;
    let expiries = nifty["minute_expiries"].clone();
    assert_eq!(expiries.as_object().unwrap().len(), 4, "{nifty}");
    held.app.stop().await;
    let year = copy.path().join("1MIN/CHAIN/NSE/NIFTY/2026");
    for day in ["2026-07-27", "2026-07-28", "2026-07-29", "2026-07-31"] {
        made_unreadable(&year.join(format!("{day}.bin.zst")));
    }
    let held = app_keeping(copy.path(), data.path()).await;
    let nifty = read(&held, MARKET_DAYS, "index:NIFTY").await;
    assert_eq!(nifty["minute_expiries"], expiries, "{nifty}");
    let changed = year.join("2026-07-28.bin.zst");
    std::fs::write(&changed, b"rewritten since").unwrap();
    let nifty = read(&held, MARKET_DAYS, "index:NIFTY").await;
    let mut left = expiries;
    left.as_object_mut().unwrap().remove("2026-07-28");
    assert_eq!(nifty["minute_expiries"], left, "{nifty}");
    held.app.stop().await;
}
