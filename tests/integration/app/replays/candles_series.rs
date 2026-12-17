use super::book_candles::RATE;
use super::candles::{closes_ms, day_of, id_of, open_candles};
use super::{REPLAYS, control};
use crate::app::Reply;
use crate::market_candle_days::{CandleApp, candle_app, candle_root};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::Side;
use time::macros::date;

const STRIKE: i64 = 2_410_000;
const NO_CHAIN: &str = "no chain file for this day";

async fn get(held: &CandleApp, path: &str) -> Reply {
    held.app.call(Method::GET, path, &held.ann, None).await
}

fn refused_on(reply: &Reply, path: &str, problem: &str) {
    assert_eq!(reply.status, 400, "{}", reply.text);
    let detail = &reply.body["error"]["details"][0];
    assert_eq!(detail["path"], path, "{}", reply.text);
    assert_eq!(detail["problem"], problem, "{}", reply.text);
}

#[tokio::test]
async fn a_candle_days_series_carry_each_candle_and_its_source() {
    let held = candle_app(Some(&candle_root())).await;
    let oracle = day_of("NIFTY", date!(2026 - 10 - 29));
    let id = id_of(&open_candles(&held, "2026-10-29", "NIFTY").await);
    let spot = get(&held, &format!("{REPLAYS}/{id}/series?of=spot")).await;
    assert_eq!(spot.status, 200, "{}", spot.text);
    let closes: Vec<Option<i64>> = (0..oracle.len())
        .map(|frame| oracle.spot(frame).close())
        .collect();
    assert_eq!(spot.body["value"], json!(closes));
    assert_eq!(spot.body["from_ts"], json!(closes_ms(&oracle)[0]));
    assert_eq!(spot.body["source"], "candles");
    assert_eq!(spot.body["step_seconds"], 60);
    assert!(spot.body.get("key").is_none(), "{}", spot.text);
    let leg = format!("{REPLAYS}/{id}/series?of=ce&strike_paise={STRIKE}");
    let leg = get(&held, &leg).await;
    assert_eq!(leg.status, 200, "{}", leg.text);
    let volumes: Vec<Option<u64>> = (0..oracle.len())
        .map(|frame| {
            oracle
                .leg(frame, Side::Call, 0)
                .and_then(|cell| cell.volume())
        })
        .collect();
    assert_eq!(leg.body["volume"], json!(volumes));
    assert_eq!(leg.body["value"][2], Value::Null);
    assert!(leg.body.get("key").is_none(), "{}", leg.text);
    held.app.stop().await;
}

#[tokio::test]
async fn the_chain_on_a_date_both_hold_is_the_candle_files() {
    let held = candle_app(Some(&candle_root())).await;
    let oracle = day_of("NIFTY", date!(2026 - 10 - 29));
    let closes = closes_ms(&oracle);
    let id = id_of(&open_candles(&held, "2026-10-29", "NIFTY").await);
    let seek = json!({"action": "seek", "ts": closes[3]});
    let moved = control(&held.app, &held.ann, &id, seek).await;
    assert_eq!(moved.status, 200, "{}", moved.text);
    let between = closes[3] - 1;
    let chain = get(&held, &format!("{REPLAYS}/{id}/chain?ts={between}")).await;
    assert_eq!(chain.status, 200, "{}", chain.text);
    assert_eq!(chain.body["source"], "candles");
    assert_eq!(chain.body["greeks_source"], "fyers_or_computed");
    assert_eq!(chain.body["ts"], closes[2]);
    let unrated = &chain.body["strikes"][4]["ce"];
    assert_eq!(
        unrated["greeks_unknown"], "no_risk_free_rate",
        "{}",
        chain.text
    );
    sqlx::query(RATE).execute(&held.app.pool).await.unwrap();
    let rated = get(&held, &format!("{REPLAYS}/{id}/chain?ts={between}")).await;
    let computed = &rated.body["strikes"][4]["ce"];
    assert_eq!(computed["iv_computed"], true, "{}", rated.text);
    assert_eq!(computed["greeks_unknown"], Value::Null, "{}", rated.text);
    let call = &chain.body["strikes"][1]["ce"];
    let expected = oracle.leg(2, Side::Call, 1).unwrap();
    assert_eq!(call["ltp_paise"], json!(expected.close()));
    assert_eq!(call["volume"], json!(expected.volume()));
    let expiry = oracle.expiry().unwrap();
    let key = format!("OPT:NFO:NIFTY:{expiry}:{}:CE", oracle.strikes()[1]);
    assert_eq!(call["key"], key);
    assert_eq!(call["bid_paise"], Value::Null);
    held.app.stop().await;
}

#[tokio::test]
async fn a_spot_only_day_has_no_legs_and_no_chain() {
    let held = candle_app(Some(&candle_root())).await;
    let reply = open_candles(&held, "2018-03-01", "NIFTY").await;
    let id = id_of(&reply);
    for of in [
        "ce",
        "pe",
        "straddle",
        "atm_straddle",
        "atm_iv",
        "ce_iv",
        "pe_iv",
        "straddle_vwap",
        "atm_straddle_vwap",
    ] {
        let path = format!("{REPLAYS}/{id}/series?of={of}&strike_paise={STRIKE}");
        refused_on(&get(&held, &path).await, "of", NO_CHAIN);
    }
    let vix = get(&held, &format!("{REPLAYS}/{id}/series?of=vix")).await;
    assert_eq!(vix.body["symbol"], "NSE:INDIAVIX-INDEX", "{}", vix.text);
    let first = reply.body["grid"]["first_ts"].as_u64().unwrap();
    let chain = get(&held, &format!("{REPLAYS}/{id}/chain?ts={first}")).await;
    refused_on(&chain, "ts", NO_CHAIN);
    held.app.stop().await;
}

#[tokio::test]
async fn a_candle_days_future_is_charted_from_its_futures_file_by_expiry() {
    let held = candle_app(Some(&candle_root())).await;
    let opened = open_candles(&held, "2026-10-29", "NIFTY").await;
    let listed = json!([
        {"expiry": "2026-11-24", "symbol": "NSE:NIFTY26NOVFUT"},
        {"expiry": "2026-12-29", "symbol": "NSE:NIFTY26DECFUT"},
    ]);
    assert_eq!(opened.body["candles"]["futures"], listed, "{}", opened.text);
    let id = id_of(&opened);
    let near = get(
        &held,
        &format!("{REPLAYS}/{id}/series?of=future&expiry=2026-11-24"),
    )
    .await;
    assert_eq!(near.status, 200, "{}", near.text);
    assert_eq!(near.body["value"][0], 2_431_040, "{}", near.text);
    assert_eq!(near.body["volume"][0], 1_500, "{}", near.text);
    assert_eq!(near.body["symbol"], "NSE:NIFTY26NOVFUT");
    assert_eq!(near.body["source"], "candles");
    let absent = get(
        &held,
        &format!("{REPLAYS}/{id}/series?of=future&expiry=2026-10-27"),
    )
    .await;
    refused_on(&absent, "expiry", "not a future in this day's futures file");
    let bare = get(&held, &format!("{REPLAYS}/{id}/series?of=future")).await;
    refused_on(&bare, "expiry", "a future's expiry as YYYY-MM-DD");
    held.app.stop().await;
}
