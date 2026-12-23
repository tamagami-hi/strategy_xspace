use super::*;
use crate::limits::{LimitSettings, TARGETS};
use axum::body::{Body, to_bytes};
use axum::http::{self, StatusCode};
use ssp_core::exchange::Exchange;
use ssp_core::tables::Segment;
use std::path::{Path, PathBuf};
use std::time::Duration;
use time::macros::{date, time};
use tower::ServiceExt;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

pub(crate) fn state(gate: Gate, limits: LimitSettings) -> FeedState {
    let feed = Feed {
        archive: fixtures().join("archive"),
        store: None,
    };
    FeedState {
        configured: true,
        gate: Arc::new(gate),
        limits: Arc::new(Limits::new(limits)),
        feed: Arc::new(RwLock::new(Some(Arc::new(feed)))),
        tables: Arc::default(),
        listing: Arc::default(),
        streams: crate::stream_channel::Streams::new(crate::stream_channel::STREAM_TARGETS),
        pool: None,
        candles: None,
        lists: Default::default(),
    }
}

pub(crate) fn with_session(state: FeedState) -> FeedState {
    let tables = Tables {
        sessions: vec![SessionRow {
            id: 0,
            exchange: Exchange::Nse,
            segment: Segment::Fo,
            open: time!(09:15),
            close: time!(15:30),
            expiring_index_close: None,
            effective_from: date!(2026 - 01 - 01),
            verified: false,
            on_date: None,
        }],
        ..Tables::default()
    };
    *state.tables.write().unwrap() = Arc::new(tables);
    state
}

pub(crate) fn open() -> FeedState {
    state(Gate::Development("consumer".to_string()), TARGETS)
}

pub(crate) async fn fetch(state: FeedState, path: &str) -> (StatusCode, Value) {
    let request = http::Request::get(path).body(Body::empty()).unwrap();
    let response = router(state).oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

#[tokio::test]
async fn health_says_unconfigured_and_the_version() {
    let mut unconfigured = open();
    unconfigured.configured = false;
    let (status, body) = fetch(unconfigured, "/health").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({
            "status": "unconfigured",
            "version": env!("CARGO_PKG_VERSION"),
            "candles": "unconfigured",
        })
    );
}

#[tokio::test]
async fn health_counts_the_archived_days_once_they_are_listed() {
    let listed = open();
    let listing = crate::refresh::listing_of(&fixtures().join("archive"), 0).unwrap();
    let days = trading_dates(&listing.days).len();
    assert!(days > 0);
    *listed.listing.write().unwrap() = Some(Arc::new(listing));
    let (_, body) = fetch(listed, "/health").await;
    assert_eq!(body["archive_days"], days);
    assert!(body.get("store_days").is_none());
}

#[tokio::test]
async fn health_names_the_candle_files_ok_unreadable_or_unconfigured() {
    let (_, unset) = fetch(open(), "/health").await;
    assert_eq!(unset["candles"], "unconfigured");
    let mut readable = open();
    readable.candles = Some(Arc::new(CandleFiles {
        root: fixtures().join("candles/OHLC"),
    }));
    let (_, ok) = fetch(readable, "/health").await;
    assert_eq!(ok["candles"], "ok");
    let mut missing = open();
    missing.candles = Some(Arc::new(CandleFiles {
        root: fixtures().join("candles/no-such-root"),
    }));
    let (status, unreadable) = fetch(missing, "/health").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(unreadable["candles"], "unreadable");
}

#[tokio::test]
async fn health_says_ok_once_configured_and_needs_no_token() {
    let (status, body) = fetch(state(Gate::Closed, TARGETS), "/health").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
}

const DAYS: &str = "/api/feed/v1/days?source=index:NIFTY&from=2026-08-27&to=2026-09-01";

#[tokio::test]
async fn a_data_route_without_a_token_answers_access_required_in_the_error_envelope() {
    let (status, body) = fetch(state(Gate::Closed, TARGETS), DAYS).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "access_required");
    assert!(!body["error"]["request_id"].as_str().unwrap().is_empty());
    assert!(body["error"]["message"].as_str().is_some());
}

#[tokio::test]
async fn days_answer_in_the_envelope_with_the_fields_a_day_has() {
    let (status, body) = fetch(open(), DAYS).await;
    assert_eq!(status, StatusCode::OK);
    let days = body["data"].as_array().unwrap();
    assert_eq!(days.len(), 3);
    assert_eq!(days[0]["date"], "2026-08-27");
    assert_eq!(days[0]["axis_untrusted"], true);
    assert_eq!(days[0]["in_store"], false);
    assert!(days[0]["expiry"].as_str().is_some());
    assert!(days[0].get("seconds").is_none());
    assert_eq!(body["meta"]["source"], "archive");
    assert_eq!(body["meta"]["origin"], "chain:NIFTY");
    assert_eq!(body["meta"]["next_cursor"], Value::Null);
    assert!(!body["meta"]["request_id"].as_str().unwrap().is_empty());
}

#[tokio::test]
async fn each_refusal_carries_its_code_and_status() {
    for (path, status, code) in [
        (
            "/api/feed/v1/days?source=candles&underlying=NIFTY&from=2026-08-27&to=2026-09-01",
            StatusCode::UNPROCESSABLE_ENTITY,
            "unconfigured",
        ),
        (
            "/api/feed/v1/days?source=nothing&from=2026-08-27&to=2026-09-01",
            StatusCode::BAD_REQUEST,
            "bad_request",
        ),
        (
            "/api/feed/v1/days?source=stocks&from=never&to=2026-09-01",
            StatusCode::BAD_REQUEST,
            "bad_time",
        ),
    ] {
        let (found, body) = fetch(open(), path).await;
        assert_eq!(found, status, "{path}");
        assert_eq!(body["error"]["code"], code, "{path}");
    }
}

#[tokio::test]
async fn a_token_past_its_rate_answers_429_with_retry_after() {
    let settings = LimitSettings {
        rate_per_second: 0.001,
        burst: 1.0,
        in_flight: 2,
        wait: Duration::from_millis(5),
        ..TARGETS
    };
    let limited = state(Gate::Development("consumer".to_string()), settings);
    let (status, _) = fetch(limited.clone(), DAYS).await;
    assert_eq!(status, StatusCode::OK);
    let request = http::Request::get(DAYS).body(Body::empty()).unwrap();
    let response = router(limited).oneshot(request).await.unwrap();
    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(response.headers()["retry-after"], "1");
}
