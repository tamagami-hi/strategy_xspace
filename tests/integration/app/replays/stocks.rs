use super::{REPLAYS, control, scans_seen};
use crate::app::{Auth, Reply, TestApp};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::MatrixKind;
use ssp_core::archive::matrix::columns::Leg;
use ssp_core::archive::matrix::day::MatrixDay;
use std::path::{Path, PathBuf};
use time::macros::date;

const STOCK: &str = "M&M";
const DAY: &str = "2026-10-29";
const MILLIS: u64 = 1_000;

fn archive() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples/matrix-runs/regular")
}

async fn app() -> (TestApp, Auth) {
    let root = archive();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(root.to_str().unwrap()))]).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    (app, ann)
}

fn matrix_spot() -> (Vec<u64>, Vec<Option<i64>>) {
    let symbols = [STOCK.to_string()];
    let columns = [Column::Price(PriceField::Ltp)];
    let day = MatrixDay::open(
        &archive(),
        MatrixKind::Stocks,
        date!(2026 - 10 - 29),
        &symbols,
        &columns,
    )
    .unwrap();
    let row = day.row_of(STOCK).unwrap();
    let frames = 0..day.len();
    let seconds = frames.clone().map(|frame| day.second(frame)).collect();
    let prices = frames
        .map(|frame| day.price(frame, row, Leg::Spot, PriceField::Ltp))
        .collect();
    (seconds, prices)
}

async fn open(app: &TestApp, auth: &Auth, body: Value) -> Reply {
    scans_seen(app).await;
    app.call(Method::POST, REPLAYS, auth, Some(body)).await
}

async fn get(app: &TestApp, auth: &Auth, path: &str) -> Reply {
    app.call(Method::GET, path, auth, None).await
}

#[tokio::test]
async fn a_stocks_day_is_watched_from_its_row_of_the_stocks_file() {
    let (app, ann) = app().await;
    let (seconds, prices) = matrix_spot();
    let opened = open(&app, &ann, json!({"date": DAY, "underlying": STOCK})).await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    assert_eq!(opened.body["chain"], Value::Null);
    let (first, last) = (seconds[0], *seconds.last().unwrap());
    assert_eq!(opened.body["grid"]["first_ts"], first * MILLIS);
    assert_eq!(opened.body["grid"]["last_ts"], last * MILLIS);
    let id = opened.body["replay_id"].as_str().unwrap().to_string();
    let series = get(&app, &ann, &format!("{REPLAYS}/{id}/series?of=spot")).await;
    assert_eq!(series.status, 200, "{}", series.text);
    let after: Vec<u64> = seconds.iter().map(|second| second - first).collect();
    assert_eq!(series.body["from_ts"], first * MILLIS);
    assert_eq!(series.body["after"], json!(after));
    assert_eq!(series.body["value"], json!(prices));
    let security = series.body["key"].as_str().expect("the stock's own key");
    assert_eq!(security, format!("EQ:NSE:{STOCK}"));
    let encoded = security.replace(':', "%3A").replace('&', "%26");
    let named = get(
        &app,
        &ann,
        &format!("/api/v1/market/instruments?key={encoded}"),
    )
    .await;
    assert_eq!(named.status, 200, "{}", named.text);
    assert_eq!(named.body["underlying"], STOCK, "{}", named.text);
    assert_eq!(named.body["kind"], "EQ", "{}", named.text);
    let middle = seconds.len() / 2;
    let sought = control(
        &app,
        &ann,
        &id,
        json!({"action": "seek", "ts": seconds[middle] * MILLIS}),
    )
    .await;
    assert_eq!(sought.status, 200, "{}", sought.text);
    assert_eq!(sought.body["state"]["spot_paise"], json!(prices[middle]));
    assert_eq!(sought.body["state"]["vix_x100"], Value::Null);
    let played = control(&app, &ann, &id, json!({"action": "step", "seconds": 1})).await;
    assert_eq!(played.status, 200, "{}", played.text);
    assert!(played.body["state"]["ts"].as_u64().unwrap() > seconds[middle] * MILLIS);
    app.stop().await;
}

#[tokio::test]
async fn a_stocks_day_charts_only_its_spot_and_has_no_chain() {
    let (app, ann) = app().await;
    let opened = open(&app, &ann, json!({"date": DAY, "underlying": STOCK})).await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    let id = opened.body["replay_id"].as_str().unwrap().to_string();
    for of in [
        "vix",
        "atm_straddle",
        "ce&strike_paise=100000",
        "atm_iv",
        "pe_iv&strike_paise=100000",
        "straddle_vwap&strike_paise=100000&width_seconds=60",
        "atm_straddle_vwap",
    ] {
        let refused = get(&app, &ann, &format!("{REPLAYS}/{id}/series?of={of}")).await;
        assert_eq!(refused.status, 400, "{of}: {}", refused.text);
        assert_eq!(refused.body["error"]["details"][0]["path"], "of");
    }
    let ts = opened.body["grid"]["first_ts"].as_u64().unwrap();
    let chain = get(&app, &ann, &format!("{REPLAYS}/{id}/chain?ts={ts}")).await;
    assert_eq!(chain.status, 400, "{}", chain.text);
    app.stop().await;
}

fn mixed_archive() -> tempfile::TempDir {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures");
    let root = tempfile::tempdir().unwrap();
    for (from, relative) in [
        ("matrix", "STOCKS/2026-10-29.bin.zst"),
        ("matrix", "STOCKS/2026-10-29.p2.bin.zst"),
        ("archive", "INDICES/NIFTY/2026-10-29.bin.zst"),
    ] {
        let path = root.path().join(relative);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::copy(fixtures.join(from).join(relative), path).unwrap();
    }
    root
}

#[tokio::test]
async fn a_stock_named_in_capitals_alone_opens_as_a_stock_and_an_index_folder_as_an_index() {
    let root = mixed_archive();
    let archive = root.path().to_str().unwrap();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(archive))]).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    for stock in ["RELIANCE", "ZYDUSLIFE", "M&M"] {
        let opened = open(&app, &ann, json!({"date": DAY, "underlying": stock})).await;
        assert_eq!(opened.status, 201, "{stock}: {}", opened.text);
        assert_eq!(opened.body["chain"], Value::Null, "{stock}");
    }
    let nifty = open(&app, &ann, json!({"date": DAY, "underlying": "NIFTY"})).await;
    assert_eq!(nifty.status, 201, "{}", nifty.text);
    assert!(nifty.body["chain"]["strikes"].is_array(), "{}", nifty.text);
    let neither = open(&app, &ann, json!({"date": DAY, "underlying": "SENSEX"})).await;
    assert_eq!(neither.status, 404, "{}", neither.text);
    app.stop().await;
}

#[tokio::test]
async fn a_symbol_or_a_day_the_stocks_file_lacks_is_not_found() {
    let (app, ann) = app().await;
    for (date, underlying) in [(DAY, "NOSUCHSTOCK"), ("2026-10-28", STOCK)] {
        let missing = open(&app, &ann, json!({"date": date, "underlying": underlying})).await;
        assert_eq!(
            missing.status, 404,
            "{underlying} on {date}: {}",
            missing.text
        );
    }
    app.stop().await;
}

#[tokio::test]
async fn an_index_day_still_opens_with_its_chain() {
    let (app, ann) = app().await;
    let opened = open(&app, &ann, json!({"date": DAY, "underlying": "NIFTY"})).await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    assert!(
        opened.body["chain"]["strikes"]
            .as_array()
            .is_some_and(|strikes| !strikes.is_empty())
    );
    app.stop().await;
}
