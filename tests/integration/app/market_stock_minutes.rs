use crate::app::{Reply, TestApp};
use crate::market_candle_days::{CandleApp, candle_app, candle_archive, candle_root};
use crate::replays::candles::{id_of, open_candles};
use crate::replays::scans_seen;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::db::source_days;
use ssp_app::jobs::queue::{self, Kind};
use ssp_core::scan::candles::equity_record;
use std::path::Path;
use std::time::Duration;

const CANDLE_DAYS: &str = "/api/v1/market/candle-days";
const UNDERLYINGS: &str = "/api/v1/market/underlyings";
const EQUITY_27: &str = "1MIN/EQUITY/NSE/2024/2024-03-27.bin.zst";

async fn get(held: &CandleApp, path: &str) -> Reply {
    let reply = held.app.call(Method::GET, path, &held.ann, None).await;
    assert_eq!(reply.status, 200, "{path}: {}", reply.text);
    reply
}

async fn stock_days(held: &CandleApp, stock: &str) -> Value {
    get(held, &format!("{CANDLE_DAYS}?source=stock:{stock}"))
        .await
        .body
}

pub async fn read_lists(held: &CandleApp) {
    for _ in 0..100 {
        let answer = stock_days(held, "M%26M").await;
        if answer["unread_days"] == 0 {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the EQUITY headers were not read within five seconds");
}

async fn app_over(candles: &Path) -> CandleApp {
    let archive = candle_archive();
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

fn entry<'a>(catalogue: &'a Value, kind: &str, name: &str) -> Option<&'a Value> {
    let listed = catalogue["underlyings"].as_array().unwrap();
    listed
        .iter()
        .find(|entry| entry["kind"] == kind && entry["name"] == name)
}

#[tokio::test]
async fn a_stock_s_minute_days_are_the_equity_days_whose_header_lists_it() {
    let held = candle_app(Some(&candle_root())).await;
    read_lists(&held).await;
    let mm = stock_days(&held, "M%26M").await;
    let expected = json!([
        {"date": "2024-03-27", "spot": true, "spot_unknown": null, "chain": false, "futures": false},
        {"date": "2024-03-28", "spot": true, "spot_unknown": null, "chain": false, "futures": false},
    ]);
    assert_eq!(mm["days"], expected, "{mm}");
    assert_eq!(mm["unread_days"], 0);
    assert_eq!(mm["reason"], Value::Null);
    let zydus = stock_days(&held, "ZYDUSLIFE").await;
    assert_eq!(zydus["days"], json!([]), "{zydus}");
    assert_eq!(zydus["reason"], Value::Null, "{zydus}");
    held.app.stop().await;
}

#[tokio::test]
async fn a_refused_equity_header_leaves_its_day_unknown_and_names_the_file() {
    let copy = tempfile::tempdir().unwrap();
    crate::archive::copy_tree(&candle_root(), copy.path());
    std::fs::write(copy.path().join(EQUITY_27), b"not a candle file").unwrap();
    let held = app_over(copy.path()).await;
    read_lists(&held).await;
    let mm = stock_days(&held, "M%26M").await;
    let expected = json!([
        {"date": "2024-03-27", "spot": null, "spot_unknown": "refused", "chain": false, "futures": false},
        {"date": "2024-03-28", "spot": true, "spot_unknown": null, "chain": false, "futures": false},
    ]);
    assert_eq!(mm["days"], expected, "{mm}");
    assert_eq!(mm["unreadable"], json!([EQUITY_27]), "{mm}");
    held.app.stop().await;
}

#[tokio::test]
async fn a_stock_s_own_chain_folder_marks_its_chain_days() {
    let copy = tempfile::tempdir().unwrap();
    crate::archive::copy_tree(&candle_root(), copy.path());
    let chain = copy.path().join("1MIN/CHAIN/NSE/M_M/2024");
    std::fs::create_dir_all(&chain).unwrap();
    let nifty = candle_root().join("1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst");
    std::fs::copy(nifty, chain.join("2024-03-28.bin.zst")).unwrap();
    let held = app_over(copy.path()).await;
    read_lists(&held).await;
    let mm = stock_days(&held, "M%26M").await;
    assert_eq!(
        mm["days"][1],
        json!({"date": "2024-03-28", "spot": true, "spot_unknown": null, "chain": true, "futures": false})
    );
    assert_eq!(mm["days"][0]["chain"], false, "{mm}");
    held.app.stop().await;
}

#[tokio::test]
async fn a_stock_s_futures_folders_on_either_exchange_mark_and_add_its_days() {
    let copy = tempfile::tempdir().unwrap();
    crate::archive::copy_tree(&candle_root(), copy.path());
    with_futures(
        copy.path(),
        &[("NSE/M_M", "2024-03-28"), ("BSE/M_M", "2024-04-01")],
    );
    let held = app_over(copy.path()).await;
    read_lists(&held).await;
    let mm = stock_days(&held, "M%26M").await;
    let expected = json!([
        {"date": "2024-03-27", "spot": true, "spot_unknown": null, "chain": false, "futures": false},
        {"date": "2024-03-28", "spot": true, "spot_unknown": null, "chain": false, "futures": true},
        {"date": "2024-04-01", "spot": false, "spot_unknown": "no_cash_candle", "chain": false, "futures": true},
    ]);
    assert_eq!(mm["days"], expected, "{mm}");
    held.app.stop().await;
}

fn with_futures(root: &Path, held: &[(&str, &str)]) {
    let future = candle_root().join("1MIN/FUTURES/NSE/NIFTY/2026/2026-10-29.bin.zst");
    for (folder, day) in held {
        let folder = root.join(format!("1MIN/FUTURES/{folder}/2024"));
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::copy(&future, folder.join(format!("{day}.bin.zst"))).unwrap();
    }
}

#[tokio::test]
async fn a_day_without_a_cash_candle_reads_its_spot_unknown_and_says_why() {
    let copy = tempfile::tempdir().unwrap();
    crate::archive::copy_tree(&candle_root(), copy.path());
    with_futures(
        copy.path(),
        &[("BSE/M_M", "2024-04-01"), ("NSE/ZYDUSLIFE", "2024-03-28")],
    );
    let held = app_over(copy.path()).await;
    read_lists(&held).await;
    let mm = stock_days(&held, "M%26M").await;
    let no_file = json!({"date": "2024-04-01", "spot": false, "spot_unknown": "no_cash_candle", "chain": false, "futures": true});
    assert_eq!(mm["days"][2], no_file, "{mm}");
    assert_eq!(mm["no_cash_days"], 1, "{mm}");
    assert_eq!(mm["unread_days"], 0, "{mm}");
    let zydus = stock_days(&held, "ZYDUSLIFE").await;
    let unlisted = json!([{"date": "2024-03-28", "spot": false, "spot_unknown": "no_cash_candle", "chain": false, "futures": true}]);
    assert_eq!(zydus["days"], unlisted, "{zydus}");
    assert_eq!(zydus["no_cash_days"], 1, "{zydus}");
    held.app.stop().await;
}

#[tokio::test]
async fn the_catalogue_names_each_stock_the_equity_headers_list() {
    let held = candle_app(Some(&candle_root())).await;
    read_lists(&held).await;
    let catalogue = get(&held, UNDERLYINGS).await.body;
    let tcs = entry(&catalogue, "stock", "TCS").expect("TCS is listed");
    assert_eq!(tcs["sources"], json!(["minutes"]), "{tcs}");
    assert_eq!(tcs["exchange"], "NSE");
    assert_eq!(tcs["backtestable"], false);
    assert_eq!(tcs["reasons"][0]["code"], "minutes_only");
    assert_eq!(
        tcs["reasons"][0]["message"],
        "the archive holds no day of TCS; FYERS's minute candles hold its cash minutes in the EQUITY files, which a replay and an ohlc run read"
    );
    let mm = entry(&catalogue, "stock", "M&M").unwrap();
    assert_eq!(mm["sources"], json!(["seconds", "minutes"]), "{mm}");
    assert_eq!(mm["minute_instruments"], json!(["equity"]), "{mm}");
    let zydus = entry(&catalogue, "stock", "ZYDUSLIFE").unwrap();
    assert_eq!(zydus["sources"], json!(["seconds"]), "{zydus}");
    assert_eq!(catalogue["equity_days_unread"], 0, "{catalogue}");
    let ranged = format!("{UNDERLYINGS}?from=2026-10-01&to=2026-10-31");
    let ranged = get(&held, &ranged).await.body;
    assert!(entry(&ranged, "stock", "TCS").is_none(), "{ranged}");
    let mm = entry(&ranged, "stock", "M&M").unwrap();
    assert_eq!(mm["sources"], json!(["seconds"]), "{mm}");
    held.app.stop().await;
}

#[tokio::test]
async fn the_catalogue_offers_minutes_for_a_stock_s_options_and_futures_its_candles_hold() {
    let copy = tempfile::tempdir().unwrap();
    crate::archive::copy_tree(&candle_root(), copy.path());
    let nifty = candle_root().join("1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst");
    let future = candle_root().join("1MIN/FUTURES/NSE/NIFTY/2026/2026-10-29.bin.zst");
    for (from, folder) in [(&nifty, "CHAIN/NSE/M_M"), (&future, "FUTURES/BSE/TCS")] {
        let held = copy.path().join(format!("1MIN/{folder}/2024"));
        std::fs::create_dir_all(&held).unwrap();
        std::fs::copy(from, held.join("2024-03-28.bin.zst")).unwrap();
    }
    let held = app_over(copy.path()).await;
    read_lists(&held).await;
    let catalogue = get(&held, UNDERLYINGS).await.body;
    let mm = entry(&catalogue, "stock", "M&M").unwrap();
    assert_eq!(
        mm["minute_instruments"],
        json!(["options", "equity"]),
        "{mm}"
    );
    let tcs = entry(&catalogue, "stock", "TCS").unwrap();
    assert_eq!(
        tcs["minute_instruments"],
        json!(["futures", "equity"]),
        "{tcs}"
    );
    assert_eq!(
        tcs["reasons"][0]["message"],
        "the archive holds no day of TCS; FYERS's minute candles hold its futures and its cash minutes in the EQUITY files, which a replay and an ohlc run read"
    );
    let ranged = get(
        &held,
        &format!("{UNDERLYINGS}?from=2024-03-27&to=2024-03-27"),
    )
    .await
    .body;
    let mm = entry(&ranged, "stock", "M&M").unwrap();
    assert_eq!(mm["minute_instruments"], json!(["equity"]), "{mm}");
    held.app.stop().await;
}

#[tokio::test]
async fn a_stock_only_the_equity_files_hold_opens_in_a_replay() {
    let held = candle_app(Some(&candle_root())).await;
    read_lists(&held).await;
    let reply = open_candles(&held, "2024-03-28", "TCS").await;
    id_of(&reply);
    assert_eq!(
        reply.body["candles"]["files"],
        json!(["1MIN/EQUITY/NSE/2024/2024-03-28.bin.zst"])
    );
    held.app.stop().await;
}

async fn scan_again(held: &CandleApp) {
    let app = &held.app;
    let mut connection = app.pool.acquire().await.unwrap();
    let now = app.clock.now();
    queue::enqueue(&mut connection, None, Kind::MarketScan, &json!({}), now)
        .await
        .unwrap();
    drop(connection);
    for _ in 0..200 {
        if !queue::has_pending(&app.pool, Kind::MarketScan)
            .await
            .unwrap()
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the market scan did not finish within ten seconds");
}

#[tokio::test]
async fn a_stock_s_derivative_folders_are_read_when_the_catalogue_is_built_not_on_each_ask() {
    let copy = tempfile::tempdir().unwrap();
    crate::archive::copy_tree(&candle_root(), copy.path());
    let held = app_over(copy.path()).await;
    read_lists(&held).await;
    let future = candle_root().join("1MIN/FUTURES/NSE/NIFTY/2026/2026-10-29.bin.zst");
    let folder = copy.path().join("1MIN/FUTURES/BSE/TCS/2024");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::copy(&future, folder.join("2024-03-28.bin.zst")).unwrap();
    let before = get(&held, UNDERLYINGS).await.body;
    let tcs = entry(&before, "stock", "TCS").unwrap();
    assert_eq!(tcs["minute_instruments"], json!(["equity"]), "{tcs}");
    scan_again(&held).await;
    let after = get(&held, UNDERLYINGS).await.body;
    let tcs = entry(&after, "stock", "TCS").unwrap();
    assert_eq!(
        tcs["minute_instruments"],
        json!(["futures", "equity"]),
        "{tcs}"
    );
    held.app.stop().await;
}

fn emptied_equity() -> tempfile::TempDir {
    let copy = tempfile::tempdir().unwrap();
    crate::archive::copy_tree(&candle_root(), copy.path());
    let equity = copy.path().join("1MIN/EQUITY/NSE/2024");
    for entry in std::fs::read_dir(&equity).unwrap() {
        std::fs::write(entry.unwrap().path(), b"").unwrap();
    }
    copy
}

#[tokio::test]
async fn with_no_equity_record_each_equity_day_is_unread_and_a_day_without_cash_is_counted_apart() {
    let copy = emptied_equity();
    with_futures(copy.path(), &[("BSE/M_M", "2024-04-01")]);
    let archive = candle_archive();
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.path().to_str()),
        ("SSP_CANDLES_DIR", copy.path().to_str()),
    ];
    let morning = time::macros::datetime!(2026-10-30 11:00:00 +05:30);
    let app = TestApp::start_held(morning, &changes).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let held = CandleApp::holding(app, ann, archive);
    tokio::time::sleep(Duration::from_millis(200)).await;
    let mm = stock_days(&held, "M%26M").await;
    let unknown = json!([
        {"date": "2024-03-27", "spot": null, "spot_unknown": "unread", "chain": false, "futures": false},
        {"date": "2024-03-28", "spot": null, "spot_unknown": "unread", "chain": false, "futures": false},
        {"date": "2024-04-01", "spot": false, "spot_unknown": "no_cash_candle", "chain": false, "futures": true},
    ]);
    assert_eq!(mm["days"], unknown, "{mm}");
    assert_eq!(mm["unread_days"], 2, "{mm}");
    assert_eq!(mm["no_cash_days"], 1, "{mm}");
    assert_eq!(mm["unreadable"], json!([]), "{mm}");
    held.app.stop().await;
}

#[tokio::test]
async fn the_equity_records_name_each_day_s_stocks_without_reading_a_header() {
    let copy = emptied_equity();
    let held = app_over(copy.path()).await;
    let later = time::OffsetDateTime::now_utc() + time::Duration::days(1);
    for date in [
        time::macros::date!(2024 - 03 - 27),
        time::macros::date!(2024 - 03 - 28),
    ] {
        let record = equity_record(&candle_root(), date);
        source_days::put(&held.app.pool, &record, later)
            .await
            .unwrap();
    }
    let expected = json!([
        {"date": "2024-03-27", "spot": true, "spot_unknown": null, "chain": false, "futures": false},
        {"date": "2024-03-28", "spot": true, "spot_unknown": null, "chain": false, "futures": false},
    ]);
    let mut mm = Value::Null;
    for _ in 0..30 {
        mm = stock_days(&held, "M%26M").await;
        if mm["days"] == expected {
            break;
        }
        tokio::time::sleep(Duration::from_millis(150)).await;
    }
    assert_eq!(mm["days"], expected, "{mm}");
    assert_eq!(mm["unread_days"], 0, "{mm}");
    held.app.stop().await;
}
