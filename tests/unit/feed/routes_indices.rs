use super::*;
use crate::http::tests::{fetch, open, with_session};
use axum::http::StatusCode;
use ssp_core::feed::candle_files::CandleFiles;
use std::path::{Path, PathBuf};

fn candles(root: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/candles")
        .join(root)
}

fn over(root: &str, listed: bool) -> FeedState {
    let mut state = with_session(open());
    state.candles = Some(Arc::new(CandleFiles {
        root: candles(root),
    }));
    if listed {
        list_indices(&state);
    }
    state
}

const DAY: &str = "from=2024-03-28T09:15:00%2B05:30&to=2024-03-28T09:20:00%2B05:30";

#[tokio::test]
async fn the_indices_answer_once_listed_with_their_names_and_dates() {
    let (status, body) = fetch(over("OHLC", false), "/api/feed/v1/indices").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{body}");
    assert_eq!(body["error"]["code"], "unconfigured");
    let (status, body) = fetch(over("OHLC", true), "/api/feed/v1/indices").await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rows = body["data"].as_array().unwrap();
    let nifty100 = rows.iter().find(|row| row["name"] == "NIFTY100").unwrap();
    assert_eq!(
        nifty100,
        &json!({"name": "NIFTY100", "exchange": "NSE", "key": "IDX:NSE:NIFTY100", "first_date": "2024-03-28", "last_date": "2024-03-28"})
    );
    let (_, body) = fetch(over("INDICES", true), "/api/feed/v1/indices").await;
    let rows = body["data"].as_array().unwrap();
    assert_eq!(rows[0]["name"], "NIFTY 200");
    assert_eq!(rows[0]["key"], "IDX:NSE:NIFTY 200");
    assert_eq!(rows[1]["name"], "NIFTY MIDSMALLCAP 400");
    assert!(rows[1].get("key").is_none());
}

#[tokio::test]
async fn a_listed_index_s_candles_are_answered_and_its_seconds_and_options_are_not() {
    let state = over("OHLC", true);
    let path = format!("/api/feed/v1/candles?key=IDX:NSE:NIFTY100&timeframe=1m&{DAY}");
    let (status, body) = fetch(state.clone(), &path).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"].as_array().unwrap().len(), 5);
    let unlisted = over("OHLC", false);
    let (status, body) = fetch(unlisted, &path).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "key_kind_mismatch");
    let made_up = path.replace("NIFTY100", "NOSUCH");
    let (status, body) = fetch(state.clone(), &made_up).await;
    assert_eq!(
        body["error"]["code"], "key_kind_mismatch",
        "{status} {body}"
    );
    let seconds = format!("/api/feed/v1/seconds?key=IDX:NSE:NIFTY100&fields=ltp&{DAY}");
    let (status, body) = fetch(state.clone(), &seconds).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let option = format!(
        "/api/feed/v1/candles?key=OPT:NFO:NIFTY100:2024-04-25:2300000:CE&timeframe=1m&{DAY}"
    );
    let (status, body) = fetch(state.clone(), &option).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    let chain =
        "/api/feed/v1/chain?source=candles&underlying=NIFTY100&ts=2024-03-28T10:00:00%2B05:30";
    let (status, body) = fetch(state, chain).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
}

#[tokio::test]
async fn a_listed_index_is_found_by_its_key_and_its_days_hold_its_spot_alone() {
    let state = over("INDICES", true);
    let (status, body) = fetch(
        state.clone(),
        "/api/feed/v1/instruments?key=IDX%3ANSE%3ANIFTY%20200",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["has_seconds"], false);
    assert_eq!(
        body["data"]["candle_timeframes"].as_array().unwrap().len(),
        8
    );
    let days =
        "/api/feed/v1/days?source=candles&underlying=NIFTY%20200&from=2024-03-01&to=2024-03-31";
    let (status, body) = fetch(state, days).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["data"],
        json!([{"date": "2024-03-27", "spot": true}, {"date": "2024-03-28", "spot": true}])
    );
}

#[tokio::test]
async fn an_index_the_classifier_knows_keeps_its_chain_and_contracts_once_the_indices_are_listed() {
    let state = over("OHLC", true);
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/archive");
    let listing = crate::refresh::listing_of(&archive, 0).unwrap();
    *state.listing.write().unwrap() = Some(Arc::new(listing));
    let days = "/api/feed/v1/days?source=candles&underlying=NIFTY&from=2026-10-29&to=2026-10-29";
    let (status, body) = fetch(state.clone(), days).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(
        body["data"],
        json!([{"date": "2026-10-29", "spot": true, "chain": true, "vix": true, "futures": true, "expiry": "2026-11-03"}])
    );
    let listed = "/api/feed/v1/instruments?underlying=SENSEX&date=2024-03-28";
    let (status, body) = fetch(state, listed).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let held = |kind: &str| {
        let rows = body["data"].as_array().unwrap();
        rows.iter().filter(|row| row["kind"] == kind).count()
    };
    assert_eq!((held("IDX"), held("FUT"), held("OPT")), (1, 1, 202));
}

#[tokio::test]
async fn a_listed_index_s_contracts_are_never_served_as_a_stock_s() {
    let state = over("SIDS", false);
    let held = CandleFiles {
        root: candles("SIDS"),
    };
    let place = ssp_core::candles::names::Place {
        timeframe: ssp_core::candles::names::Timeframe::MINUTE,
        segment: ssp_core::candles::names::Segment::Futures,
        exchange: ssp_core::exchange::Exchange::Nse,
        folder: Some("NIFTYNXT50".to_string()),
        date: time::macros::date!(2026 - 10 - 29),
    };
    let header = ssp_core::candles::read::candle_header(&held.root, &place).unwrap();
    let expiry = header.instruments[0].expiry.unwrap();
    let named = InstrumentKey::parse("IDX:NSE:NIFTYNXT50").unwrap();
    let row = IndexRow {
        name: "NIFTYNXT50".to_string(),
        exchange: place.exchange,
        key: Some(named),
        first_date: place.date,
        last_date: place.date,
    };
    *state.lists.indices.write().unwrap() = Some(Arc::new(vec![row]));
    let path = format!(
        "/api/feed/v1/candles?key=SFUT:NFO:NIFTYNXT50:{expiry}&timeframe=1m&from=2026-10-29&to=2026-10-30"
    );
    let (status, body) = fetch(state.clone(), &path).await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{body}");
    assert_eq!(body["error"]["code"], "key_kind_mismatch");
    let (status, body) = fetch(state, &path.replace("NIFTYNXT50", "M%26M")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
}
