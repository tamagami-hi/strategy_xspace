use super::*;
use crate::envelope::{Pairs, keys_of};
use crate::http::Tables;
use crate::http::tests::{fetch, open};
use crate::refresh::listing_of;
use crate::routes::resolved;
use axum::extract::Query;
use axum::http::{StatusCode, Uri};
use ssp_core::registry::register::source_of;
use ssp_core::scan::{ScanKind, ScanRecord, ScanState, Scanned};
use std::path::{Path, PathBuf};

fn v1(path: &str) -> String {
    format!("/api/feed/v1/{path}")
}

fn archive() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/archive")
}

fn listed(accepted: bool) -> FeedState {
    let state = open();
    let listing = listing_of(&archive(), 0).unwrap();
    let mut scanned = Scanned::default();
    for day in listing.days.iter().filter(|_| accepted) {
        let source = source_of(day.files.underlying);
        let (kind, state) = (ScanKind::ArchiveChain, ScanState::Accepted);
        let record = ScanRecord::unread(day.files.date, source, kind, state);
        scanned.index.insert(&record);
    }
    *state.listing.write().unwrap() = Some(Arc::new(listing));
    let tables = Tables {
        scanned: Arc::new(scanned),
        ..Tables::default()
    };
    *state.tables.write().unwrap() = Arc::new(tables);
    state
}

#[tokio::test]
async fn every_route_refuses_a_security_id_and_names_the_key_form() {
    for path in [
        "seconds?security_id=1&fields=spot_price",
        "snapshot?security_id=1&fields=spot_price",
        "candles?security_id=1&timeframe=1m&source=derived",
        "stream?security_id=1&fields=spot_price",
        "instruments?security_id=1",
    ] {
        let (status, body) = fetch(listed(true), &v1(path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}");
        assert_eq!(body["error"]["code"], "bad_request", "{path}");
        let message = body["error"]["message"].as_str().unwrap();
        assert!(message.contains("key="), "{path}: {message}");
    }
}

#[test]
fn a_percent_encoded_key_reaches_the_parser_whole() {
    let uri: Uri = "/seconds?key=EQ%3ANSE%3AM%26M&fields=ltp".parse().unwrap();
    let Query(pairs) = Query::<Pairs>::try_from_uri(&uri).unwrap();
    let given = keys_of(&pairs).unwrap();
    assert_eq!(given, ["EQ:NSE:M&M"]);
    let key = parse_address(&given[0]).unwrap();
    assert_eq!((key.kind(), key.name()), (Kind::Eq, "M&M"));
}

#[tokio::test]
async fn repeated_keys_ask_each_and_a_comma_list_is_one_text_refused() {
    let given = ["IDX:NSE:NIFTY".to_string(), "IDX:NSE:INDIAVIX".to_string()];
    let asked = resolved(&given, None, 50).unwrap();
    let keys: Vec<String> = asked.iter().map(|(key, _)| key.to_string()).collect();
    assert_eq!(keys, given);
    let joined = ["IDX:NSE:NIFTY,IDX:NSE:INDIAVIX".to_string()];
    assert_eq!(
        resolved(&joined, None, 50).unwrap_err().code(),
        "key_malformed"
    );
    let path = v1(
        "snapshot?key=IDX:NSE:NIFTY,IDX:NSE:INDIAVIX&fields=spot_price&ts=2026-10-29T09:15:02%2B05:30",
    );
    let (status, body) = fetch(listed(true), &path).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "key_malformed");
}

#[tokio::test]
async fn a_day_lists_its_keys_in_order_and_the_cursor_goes_on_after_the_last() {
    let first = v1("instruments?underlying=NIFTY&date=2026-10-29&kind=OPT&limit=2");
    let (status, body) = fetch(listed(true), &first).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rows = body["data"].as_array().unwrap();
    assert_eq!(rows.len(), 2);
    let keys: Vec<InstrumentKey> = rows
        .iter()
        .map(|row| InstrumentKey::parse(row["key"].as_str().unwrap()).unwrap())
        .collect();
    assert!(keys[0] < keys[1]);
    assert_eq!(rows[0]["kind"], "OPT");
    assert_eq!(rows[0]["has_seconds"], true);
    assert_eq!(rows[0]["candle_timeframes"], json!([]));
    assert!(rows[0].get("security_id").is_none());
    assert!(rows[0]["first_date"].as_str().is_some());
    let cursor = body["meta"]["next_cursor"].as_str().unwrap().to_string();
    assert_eq!(cursor, keys[1].to_string());
    let next = format!("{first}&cursor={cursor}");
    let (_, body) = fetch(listed(true), &next).await;
    let after = InstrumentKey::parse(body["data"][0]["key"].as_str().unwrap()).unwrap();
    assert!(after > keys[1]);
    let (status, body) = fetch(listed(true), &format!("{first}&cursor=72")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "key_malformed");
}

#[tokio::test]
async fn a_listing_names_what_it_lacks() {
    for (path, lacking) in [
        ("instruments?underlying=NIFTY", "date"),
        ("instruments?date=2026-10-29", "underlying"),
        ("instruments", "underlying and date"),
    ] {
        let (status, body) = fetch(listed(true), &v1(path)).await;
        assert_eq!(status, StatusCode::BAD_REQUEST, "{path}");
        let message = body["error"]["message"].as_str().unwrap();
        assert!(message.ends_with(lacking), "{path}: {message}");
    }
}

#[tokio::test]
async fn one_instrument_is_asked_by_its_key_alone() {
    let (status, body) = fetch(listed(true), &v1("instruments?key=IDX%3ANSE%3ANIFTY")).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["key"], "IDX:NSE:NIFTY");
    assert!(body["data"]["first_date"].as_str().is_some());
    let beside = v1("instruments?key=IDX:NSE:NIFTY&underlying=NIFTY");
    let (status, body) = fetch(listed(true), &beside).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "bad_request");
    let (_, body) = fetch(listed(true), &v1("instruments?key=72")).await;
    assert_eq!(body["error"]["code"], "key_malformed");
    let absent = v1("instruments?key=OPT:NFO:NIFTY:2031-01-01:2420000:CE");
    let (status, body) = fetch(listed(true), &absent).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(body["error"]["code"], "unknown_security");
    let (status, _) = fetch(listed(false), &v1("instruments?key=IDX:NSE:NIFTY")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, _) = fetch(listed(true), &v1("instruments/1")).await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
