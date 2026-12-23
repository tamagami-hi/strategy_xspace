use super::*;
use crate::held::weight_of;
use crate::http::tests::{fetch, open, with_session};
use axum::http::StatusCode;
use ssp_core::tables::RiskFreeRateRow;
use std::path::{Path, PathBuf};
use std::sync::Arc;

const NIFTY_AT: &str =
    "/api/feed/v1/chain?source=candles&underlying=NIFTY&ts=2026-10-29T09:18:30%2B05:30";

fn candles(root: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/candles")
        .join(root)
}

fn over(root: &str) -> FeedState {
    let mut state = with_session(open());
    state.candles = Some(Arc::new(CandleFiles {
        root: candles(root),
    }));
    let mut tables = (*state.tables()).clone();
    tables.rates = vec![RiskFreeRateRow {
        id: 7,
        effective_from: time::macros::date!(2024 - 01 - 01),
        rate_ppb: 55_000_000,
    }];
    *state.tables.write().unwrap() = Arc::new(tables);
    state
}

fn core(root: &str, name: &str, ts: &str, greeks: bool) -> CandleChain {
    let state = over(root);
    let tables = state.tables();
    let pricing = Pricing {
        rates: &tables.rates,
        sessions: &tables.sessions,
    };
    let ask = ChainAsk {
        ts_ms: parse_instant(ts).unwrap(),
        strikes: Strikes::All,
        greeks,
    };
    CandleFiles {
        root: candles(root),
    }
    .chain_at(name, ask, pricing)
    .unwrap()
}

#[tokio::test]
async fn every_strike_and_side_is_the_minute_closed_by_ts() {
    let (status, body) = fetch(over("OHLC"), NIFTY_AT).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let held = core("OHLC", "NIFTY", "2026-10-29T09:18:30+05:30", false);
    assert_eq!(body["data"], candle_json(&held));
    let closed = parse_instant("2026-10-29T09:18:00+05:30").unwrap();
    assert_eq!(body["data"]["ts"], closed);
    assert_eq!(body["meta"]["source"], "candles");
    assert_eq!(body["meta"]["refused_frames"], 0);
    let rows = body["data"]["strikes"].as_array().unwrap();
    for (row, held) in rows.iter().zip(&held.strikes) {
        assert_eq!(row["ce"]["close"], json!(held.call.cell.close()));
        assert_eq!(row["pe"]["oi"], json!(held.put.cell.oi()));
        assert!(row["ce"].get("bid").is_none() && row["ce"].get("ask").is_none());
    }
    let empty = held
        .strikes
        .iter()
        .position(|row| !row.call.cell.exists())
        .expect("the fixture has a call with no candle");
    assert_eq!(rows[empty]["ce"], json!({}));
}

#[tokio::test]
async fn before_the_first_close_there_is_no_chain_and_it_is_never_cached() {
    let early = NIFTY_AT.replace("09:18:30", "09:15:30");
    let (status, body) = fetch(over("OHLC"), &early).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert_eq!(body["error"]["code"], "no_data");
    assert_eq!(
        weight_of(&NIFTY_AT.replace("/api/feed/v1", "").parse().unwrap()),
        32 << 20
    );
}

#[tokio::test]
async fn an_index_s_greeks_are_fyers_or_computed_and_marked() {
    let (status, body) = fetch(over("OHLC"), &format!("{NIFTY_AT}&greeks=1")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let held = core("OHLC", "NIFTY", "2026-10-29T09:18:30+05:30", true);
    assert_eq!(body["data"], candle_json(&held));
    let rows = body["data"]["strikes"].as_array().unwrap();
    let marked = rows
        .iter()
        .any(|row| row["ce"]["iv_computed"] == true || row["pe"]["iv_computed"] == true);
    assert!(marked, "a leg FYERS left unpriced is computed and says so");
}

#[tokio::test]
async fn a_stock_s_chain_names_what_fyers_did_not_give() {
    let asked = "/api/feed/v1/chain?source=candles&underlying=M%26M&ts=2026-10-29T15:30:00%2B05:30&greeks=1";
    let (status, body) = fetch(over("SIDS"), asked).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let held = core("SIDS", "M&M", "2026-10-29T15:30:00+05:30", true);
    assert_eq!(body["data"], candle_json(&held));
    let rows = body["data"]["strikes"].as_array().unwrap();
    assert!(
        rows.iter()
            .all(|row| row["ce"].get("iv_computed").is_none())
    );
}

#[tokio::test]
async fn atm_plus_minus_two_holds_five_strikes_and_without_source_the_archive_answers() {
    let (status, body) = fetch(over("OHLC"), &format!("{NIFTY_AT}&strikes=atm%C2%B12")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["strikes"].as_array().unwrap().len(), 5);
    let unset = with_session(open());
    let (status, body) = fetch(unset, NIFTY_AT).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    let (status, body) = fetch(
        over("OHLC"),
        &NIFTY_AT.replace("source=candles", "source=archive"),
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
}

#[tokio::test]
async fn an_archive_answer_with_no_data_names_the_candles_when_they_hold_the_day() {
    let asked = "/api/feed/v1/chain?underlying=SENSEX&ts=2024-03-28T10:00:00%2B05:30";
    let (status, body) = fetch(over("OHLC"), asked).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert!(
        body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("source=candles"),
        "{body}"
    );
    let (status, body) = fetch(with_session(open()), asked).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{body}");
    assert!(
        !body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("source=candles")
    );
}
