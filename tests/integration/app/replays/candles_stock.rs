use super::REPLAYS;
use super::candles::{id_of, open_candles};
use crate::app::Reply;
use crate::market_candle_days::{CandleApp, candle_app, candle_root, fixtures};
use reqwest::Method;
use serde_json::{Value, json};
use time::macros::datetime;

const WIDE: &str = "2024-03-28";
const MINUTE_MS: u64 = 60_000;

async fn get(held: &CandleApp, path: &str) -> Reply {
    held.app.call(Method::GET, path, &held.ann, None).await
}

fn close_of_minute(minute: u64) -> u64 {
    let open = datetime!(2024-03-28 09:15:00 +05:30).unix_timestamp() as u64 * 1_000;
    open + (minute + 1) * MINUTE_MS
}

#[tokio::test]
async fn a_stock_opens_from_its_row_of_the_equity_file() {
    let held = candle_app(Some(&candle_root())).await;
    for (stock, open, frames) in [("M&M", 195_000, 29), ("RELIANCE", 298_000, 30)] {
        let reply = open_candles(&held, WIDE, stock).await;
        let id = id_of(&reply);
        assert_eq!(reply.body["chain"], Value::Null, "{stock}");
        let files = json!(["1MIN/EQUITY/NSE/2024/2024-03-28.bin.zst"]);
        let none = format!(
            "no futures file for this day: 1MIN/FUTURES/NSE/{}/2024/2024-03-28.bin.zst",
            stock.replace('&', "_")
        );
        let candles = json!({"files": files, "refused_frames": {}, "no_chain": null, "no_spot": null, "futures": [], "no_futures": none});
        assert_eq!(reply.body["candles"], candles, "{stock}");
        assert_eq!(reply.body["grid"]["seconds"], frames, "{stock}");
        assert_eq!(
            reply.body["grid"]["first_ts"],
            close_of_minute(0),
            "{stock}"
        );
        let state = get(&held, &format!("{REPLAYS}/{id}")).await;
        assert_eq!(state.body["spot_paise"], open + 40, "{stock}");
        assert_eq!(state.body["vix_x100"], Value::Null, "{stock}");
        let spot = get(&held, &format!("{REPLAYS}/{id}/series?of=spot")).await;
        assert_eq!(spot.status, 200, "{stock}: {}", spot.text);
        assert_eq!(spot.body["symbol"], format!("NSE:{stock}-EQ"));
        assert_eq!(spot.body["value"][0], open + 40, "{stock}");
        assert_eq!(spot.body["open"][1], open + 5, "{stock}");
        assert!(spot.body["volume"][0].is_u64(), "{stock}: {}", spot.text);
        let vix = get(&held, &format!("{REPLAYS}/{id}/series?of=vix")).await;
        assert_eq!(vix.status, 400, "{stock}: {}", vix.text);
        let first = reply.body["grid"]["first_ts"].as_u64().unwrap();
        let chain = get(&held, &format!("{REPLAYS}/{id}/chain?ts={first}")).await;
        assert_eq!(chain.status, 400, "{stock}: {}", chain.text);
    }
    held.app.stop().await;
}

#[tokio::test]
async fn a_minute_a_stock_did_not_trade_is_its_only_gap() {
    let held = candle_app(Some(&candle_root())).await;
    let reply = open_candles(&held, WIDE, "M&M").await;
    id_of(&reply);
    let missing = close_of_minute(15);
    assert_eq!(reply.body["grid"]["gaps"], json!([[missing, missing]]));
    let older = open_candles(&held, "2024-03-27", "M&M").await;
    id_of(&older);
    assert_eq!(older.body["grid"]["seconds"], 19);
    held.app.stop().await;
}

#[tokio::test]
async fn a_stock_the_days_header_or_the_catalogue_lacks_is_not_found() {
    let held = candle_app(Some(&candle_root())).await;
    crate::market_stock_minutes::read_lists(&held).await;
    for (date, stock) in [(WIDE, "ZYDUSLIFE"), (WIDE, "INFY"), ("2024-03-29", "M&M")] {
        let reply = open_candles(&held, date, stock).await;
        assert_eq!(reply.status, 404, "{stock} on {date}: {}", reply.text);
    }
    held.app.stop().await;
}

#[tokio::test]
async fn a_stock_day_with_only_its_futures_says_its_spot_is_unknown_for_want_of_a_cash_candle() {
    let copy = tempfile::tempdir().unwrap();
    crate::archive::copy_tree(&candle_root(), copy.path());
    let futures = "1MIN/FUTURES/NSE/M_M/2026/2026-10-29.bin.zst";
    let held = copy.path().join(futures);
    std::fs::create_dir_all(held.parent().unwrap()).unwrap();
    std::fs::copy(fixtures().join("candles/SIDS").join(futures), held).unwrap();
    let held = candle_app(Some(copy.path())).await;
    let reply = open_candles(&held, "2026-10-29", "M&M").await;
    let id = id_of(&reply);
    assert_eq!(reply.body["candles"]["files"], json!([futures]));
    assert_eq!(reply.body["candles"]["no_spot"], "no cash candle that day");
    let state = get(&held, &format!("{REPLAYS}/{id}")).await;
    assert_eq!(state.body["spot_paise"], Value::Null, "{}", state.text);
    held.app.stop().await;
}
