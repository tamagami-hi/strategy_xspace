use crate::db::TestDatabase;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_app::db::source_days;
use ssp_core::feed::Feed;
use ssp_core::feed::candle_files::CandleFiles;
use ssp_core::scan::candles::{equity_record, equity_source};
use ssp_core::scan::{ScanKind, ScanRecord, ScanState};
use ssp_feed::gate::Gate;
use ssp_feed::http::{FeedState, Tables, router};
use ssp_feed::limits::{Limits, TARGETS};
use ssp_feed::refresh::tables_of;
use ssp_feed::stream_channel::{STREAM_TARGETS, Streams};
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use std::time::Duration;
use time::macros::{date, datetime};
use time::{Date, OffsetDateTime};
use tower::ServiceExt;

const READ: Date = date!(2024 - 03 - 27);
const LATER: Date = date!(2024 - 03 - 28);

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn candle_root() -> PathBuf {
    fixtures().join("candles/OHLC")
}

async fn state_of(pool: &PgPool, candles: bool) -> FeedState {
    let tables = tables_of(pool, &Tables::default()).await.unwrap();
    FeedState {
        configured: true,
        gate: Arc::new(Gate::Development("consumer".to_string())),
        limits: Arc::new(Limits::new(TARGETS)),
        feed: Arc::new(RwLock::new(Some(Arc::new(Feed {
            archive: fixtures().join("archive"),
            store: None,
        })))),
        tables: Arc::new(RwLock::new(Arc::new(tables))),
        listing: Arc::default(),
        streams: Streams::new(STREAM_TARGETS),
        pool: Some(pool.clone()),
        candles: candles.then(|| {
            Arc::new(CandleFiles {
                root: candle_root(),
            })
        }),
        lists: Arc::default(),
    }
}

async fn put(pool: &PgPool, record: &ScanRecord, at: OffsetDateTime) {
    source_days::put(pool, record, at).await.unwrap();
}

async fn read_until(state: &FeedState, date: Date) {
    for _ in 0..200 {
        state.lists.stocks.fill(state.pool.clone());
        if state.lists.stocks.read().is_read(date) {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the EQUITY records of {date} were not read");
}

async fn fetch(state: &FeedState, path: &str) -> (StatusCode, Value) {
    let request = Request::get(format!("/api/feed/v1/{path}"))
        .body(Body::empty())
        .unwrap();
    let response = router(state.clone()).oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn an_index_s_candle_days_are_the_dashboard_s_in_every_field_both_have() {
    let (database, pool) = TestDatabase::migrated().await;
    let state = state_of(&pool, true).await;
    let path = "days?source=candles&underlying=NIFTY&from=2018-01-01&to=2018-12-31";
    let (status, early) = fetch(&state, path).await;
    assert_eq!(status, StatusCode::OK, "{early}");
    let expected = json!([
        {"date": "2018-03-01", "spot": true, "chain": false, "vix": true, "futures": false},
        {"date": "2018-03-02", "spot": true, "chain": false, "vix": false, "futures": false},
    ]);
    assert_eq!(early["data"], expected);
    assert_eq!(early["meta"]["source"], "candles");
    assert_eq!(early["meta"]["unread_days"], 0);
    assert_eq!(early["meta"]["unreadable"], json!([]));
    let path = "days?source=candles&underlying=NIFTY&from=2026-10-01&to=2026-10-31";
    let (_, late) = fetch(&state, path).await;
    let expected = json!([
        {"date": "2026-10-29", "spot": true, "chain": true, "vix": true, "futures": true, "expiry": "2026-11-03"},
    ]);
    assert_eq!(late["data"], expected);
    let path = "days?source=candles&underlying=SENSEX&from=2024-03-28&to=2024-03-28";
    let (_, sensex) = fetch(&state, path).await;
    let expected = json!([
        {"date": "2024-03-28", "spot": true, "chain": true, "vix": true, "futures": true, "expiry": "2024-04-05"},
    ]);
    assert_eq!(sensex["data"], expected);
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_stock_s_day_is_known_once_its_list_is_read_and_a_refused_list_says_so() {
    let (database, pool) = TestDatabase::migrated().await;
    let state = state_of(&pool, true).await;
    let scanned = datetime!(2026-12-23 10:00:00 UTC);
    put(&pool, &equity_record(&candle_root(), READ), scanned).await;
    read_until(&state, READ).await;
    let path = "days?source=candles&underlying=M%26M&from=2024-03-01&to=2024-03-31";
    let (status, unread) = fetch(&state, path).await;
    assert_eq!(status, StatusCode::OK, "{unread}");
    let expected = json!([
        {"date": "2024-03-27", "spot": true, "spot_unknown": null, "chain": false, "futures": false},
        {"date": "2024-03-28", "spot": null, "spot_unknown": "unread", "chain": false, "futures": false},
    ]);
    assert_eq!(unread["data"], expected);
    assert_eq!(unread["meta"]["unread_days"], 1);
    let refused = ScanRecord::not_accepted(
        LATER,
        equity_source(),
        ScanKind::Candle,
        ScanState::Refused,
        "the header is torn".to_string(),
    );
    put(&pool, &refused, scanned + time::Duration::seconds(1)).await;
    read_until(&state, LATER).await;
    let (_, said) = fetch(&state, path).await;
    assert_eq!(said["data"][1]["spot"], Value::Null);
    assert_eq!(said["data"][1]["spot_unknown"], "refused");
    assert_eq!(said["meta"]["unread_days"], 0);
    assert_eq!(
        said["meta"]["unreadable"],
        json!(["1MIN/EQUITY/NSE/2024/2024-03-28.bin.zst"])
    );
    put(
        &pool,
        &equity_record(&candle_root(), LATER),
        scanned + time::Duration::seconds(2),
    )
    .await;
    for _ in 0..200 {
        let (_, known) = fetch(&state, path).await;
        if known["data"][1]["spot"] == true {
            assert_eq!(known["data"][1]["spot_unknown"], Value::Null);
            database.drop(Some(pool)).await;
            return;
        }
        state.lists.stocks.fill(state.pool.clone());
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("the record that replaced the refused one was not read");
}

#[tokio::test]
async fn a_span_over_366_days_and_a_name_with_no_candles_are_refused() {
    let (database, pool) = TestDatabase::migrated().await;
    let state = state_of(&pool, true).await;
    let (status, long) = fetch(
        &state,
        "days?source=candles&underlying=NIFTY&from=2018-01-01&to=2019-01-02",
    )
    .await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "{long}");
    assert_eq!(long["error"]["code"], "span_too_large");
    let (status, year) = fetch(
        &state,
        "days?source=candles&underlying=NIFTY&from=2018-01-01&to=2019-01-01",
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{year}");
    let (status, unread) = fetch(
        &state,
        "days?source=candles&underlying=NOSUCH&from=2024-01-01&to=2024-12-31",
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "while no list is read a stock is unknown: {unread}"
    );
    let scanned = datetime!(2026-12-23 10:00:00 UTC);
    for date in [READ, LATER] {
        put(&pool, &equity_record(&candle_root(), date), scanned).await;
    }
    read_until(&state, LATER).await;
    let (status, nothing) = fetch(
        &state,
        "days?source=candles&underlying=NOSUCH&from=2024-01-01&to=2024-12-31",
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "{nothing}");
    assert_eq!(nothing["error"]["code"], "unknown_security");
    let (status, bare) = fetch(&state, "days?source=candles&from=2024-01-01&to=2024-12-31").await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{bare}");
    let (status, beside) = fetch(
        &state,
        "days?source=index:NIFTY&underlying=NIFTY&from=2026-10-29&to=2026-10-29",
    )
    .await;
    assert_eq!(status, StatusCode::BAD_REQUEST, "{beside}");
    let unset = state_of(&pool, false).await;
    let (status, unconfigured) = fetch(
        &unset,
        "days?source=candles&underlying=NIFTY&from=2024-01-01&to=2024-12-31",
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "{unconfigured}");
    assert_eq!(unconfigured["error"]["code"], "unconfigured");
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn a_scan_whose_listing_failed_is_listed_at_the_next_reload() {
    use ssp_feed::config::FeedConfig;
    use ssp_feed::refresh::keep_fresh;
    let (database, pool) = TestDatabase::migrated().await;
    let scanned = datetime!(2026-12-23 10:00:00 UTC);
    put(&pool, &equity_record(&candle_root(), LATER), scanned).await;
    let state = state_of(&pool, true).await;
    assert!(state.tables.read().unwrap().scan_mark.is_some());
    let config = FeedConfig::from_lookup(|name| match name {
        "SSP_ARCHIVE_DIR" => Some(fixtures().join("archive").display().to_string()),
        "SSP_CANDLES_DIR" => Some(candle_root().display().to_string()),
        "SSP_REQUIRE_ACCESS" => Some("false".to_string()),
        "SSP_FEED_BIND" => Some("127.0.0.1:0".to_string()),
        _ => None,
    })
    .unwrap();
    let refreshing = tokio::spawn(keep_fresh(state.clone(), config));
    let mut marked = Value::Null;
    for _ in 0..200 {
        let (_, body) = fetch(&state, "underlyings?from=2026-10-29&to=2026-10-29").await;
        let entries = body["data"]["underlyings"].as_array().cloned();
        marked = entries
            .unwrap_or_default()
            .iter()
            .find(|entry| entry["name"] == "NIFTY")
            .map_or(Value::Null, |entry| entry["minute_instruments"].clone());
        if marked.as_array().is_some_and(|held| !held.is_empty()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    refreshing.abort();
    assert!(
        marked.as_array().is_some_and(|held| !held.is_empty()),
        "the minutes were never marked: {marked}"
    );
    let (status, indices) = fetch(&state, "indices").await;
    assert_eq!(status, StatusCode::OK, "{indices}");
    database.drop(Some(pool)).await;
}
