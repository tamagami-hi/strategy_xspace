use crate::format::ARROW_TYPE;
use crate::gate::Gate;
use crate::http::tests::{fetch, open, state, with_session};
use crate::http::{FeedState, router};
use crate::limits::{LimitSettings, TARGETS};
use arrow::array::{Array, Int64Array, StringArray, UInt32Array, UInt64Array};
use arrow::ipc::reader::StreamReader;
use arrow::record_batch::RecordBatch;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use std::io::Cursor;
use std::time::Duration;
use tower::ServiceExt;

const BLANKS: &str = "/api/feed/v1/seconds?security_id=1&fields=spot_price&from=2026-09-01&to=2026-09-01T23:59:59%2B05:30&allow_untrusted=1";
const CANDLES: &str = "/api/feed/v1/candles?security_id=1&timeframe=1m&from=2026-10-29T09:15:00%2B05:30&to=2026-10-29T15:30:00%2B05:30&source=derived";

async fn bytes_of(state: FeedState, path: &str, accept: Option<&str>) -> (String, Vec<u8>) {
    let mut request = Request::get(path);
    if let Some(accept) = accept {
        request = request.header(header::ACCEPT, accept);
    }
    let response = router(state)
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::OK, "{path}");
    let kind = response.headers()[header::CONTENT_TYPE].to_str().unwrap();
    let kind = kind.to_string();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (kind, bytes.to_vec())
}

fn batch_of(bytes: Vec<u8>) -> RecordBatch {
    let mut reader = StreamReader::try_new(Cursor::new(bytes), None).unwrap();
    let batch = reader.next().unwrap().unwrap();
    assert!(reader.next().is_none());
    batch
}

fn signed(batch: &RecordBatch, name: &str, row: usize) -> Option<i64> {
    let column = batch.column_by_name(name).unwrap();
    let column = column.as_any().downcast_ref::<Int64Array>().unwrap();
    column.is_valid(row).then(|| column.value(row))
}

fn unsigned(batch: &RecordBatch, name: &str, row: usize) -> Option<u64> {
    let column = batch.column_by_name(name).unwrap();
    let column = column.as_any().downcast_ref::<UInt64Array>().unwrap();
    column.is_valid(row).then(|| column.value(row))
}

fn assert_identity(batch: &RecordBatch, row: usize, json: &Value) {
    let ids = batch.column_by_name("security_id").unwrap();
    let ids = ids.as_any().downcast_ref::<UInt32Array>().unwrap();
    assert_eq!(json!(ids.value(row)), json["security_id"]);
    let keys = batch.column_by_name("key").unwrap();
    let keys = keys.as_any().downcast_ref::<StringArray>().unwrap();
    assert_eq!(json!(keys.value(row)), json["key"]);
}

#[tokio::test]
async fn a_candle_page_ends_at_the_pages_bytes_and_its_cursor_goes_on() {
    let days = "/api/feed/v1/candles?security_id=1&timeframe=1d&from=2026-08-27T09:15:00%2B05:30&to=2026-10-30T15:30:00%2B05:30&source=derived&allow_untrusted=1";
    let (_, whole) = fetch(with_session(open()), days).await;
    let expected = whole["data"].as_array().unwrap();
    assert!(expected.len() > 1);
    assert_eq!(whole["meta"]["next_cursor"], Value::Null);
    let settings = LimitSettings {
        page_bytes: 1,
        ..TARGETS
    };
    let paged = with_session(state(Gate::Development("consumer".to_string()), settings));
    let mut joined = Vec::new();
    let mut path = days.to_string();
    loop {
        let (status, body) = fetch(paged.clone(), &path).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"].as_array().unwrap().len(), 1);
        joined.extend(body["data"].as_array().unwrap().clone());
        let Some(cursor) = body["meta"]["next_cursor"].as_str() else {
            break;
        };
        path = format!("{days}&cursor={cursor}");
    }
    assert_eq!(&joined, expected);
}

#[tokio::test]
async fn seconds_carry_the_same_values_in_json_arrow_and_csv_absent_as_absent() {
    let (_, json_body) = fetch(open(), BLANKS).await;
    let rows = json_body["data"]["rows"].as_array().unwrap();
    assert!(rows.iter().any(|row| row.get("spot_price").is_none()));
    assert!(rows.iter().any(|row| row.get("spot_price").is_some()));
    let arrow_path = format!("{BLANKS}&format=arrow");
    let (kind, bytes) = bytes_of(open(), &arrow_path, None).await;
    assert_eq!(kind, ARROW_TYPE);
    let batch = batch_of(bytes);
    assert_eq!(batch.num_rows(), rows.len());
    let csv_path = format!("{BLANKS}&format=csv");
    let (_, csv) = bytes_of(open(), &csv_path, None).await;
    let csv = String::from_utf8(csv).unwrap();
    let lines: Vec<&str> = csv.lines().skip(1).collect();
    assert_eq!(lines.len(), rows.len());
    for (at, (row, line)) in rows.iter().zip(&lines).enumerate() {
        assert_identity(&batch, at, row);
        assert_eq!(json!(unsigned(&batch, "ts", at)), row["ts"]);
        let spot = signed(&batch, "spot_price", at);
        assert_eq!(spot, row.get("spot_price").and_then(Value::as_i64));
        let cells: Vec<&str> = line.split(',').collect();
        assert_eq!(cells[0], row["ts"].to_string());
        let written = spot.map_or(String::new(), |spot| spot.to_string());
        assert_eq!(cells[4], written);
    }
}

#[tokio::test]
async fn the_accept_header_asks_for_the_same_arrow_as_the_format_word() {
    let by_word = bytes_of(open(), &format!("{BLANKS}&format=arrow"), None).await;
    let by_accept = bytes_of(open(), BLANKS, Some(ARROW_TYPE)).await;
    assert_eq!(by_accept.0, ARROW_TYPE);
    assert_eq!(by_accept.1, by_word.1);
}

#[tokio::test]
async fn derived_candles_carry_the_same_bars_in_json_and_arrow() {
    let (status, body) = fetch(with_session(open()), CANDLES).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let bars = body["data"].as_array().unwrap();
    assert!(!bars.is_empty());
    let accepted = bytes_of(with_session(open()), CANDLES, Some(ARROW_TYPE)).await;
    let batch = batch_of(accepted.1);
    assert_eq!(batch.num_rows(), bars.len());
    for (at, bar) in bars.iter().enumerate() {
        assert_identity(&batch, at, bar);
        assert_eq!(json!(unsigned(&batch, "ts_open", at)), bar["ts_open"]);
        assert_eq!(json!(unsigned(&batch, "ts_close", at)), bar["ts_close"]);
        for name in ["open_paise", "high_paise", "low_paise", "close_paise"] {
            assert_eq!(json!(signed(&batch, name, at)), bar[name], "{name}");
        }
        assert_eq!(unsigned(&batch, "volume", at), None);
        assert!(bar.get("volume").is_none());
    }
}

#[tokio::test]
async fn a_read_past_its_time_answers_span_too_large() {
    let gate = Gate::Development("consumer".to_string());
    let hurried = LimitSettings {
        read_limit: Duration::ZERO,
        ..TARGETS
    };
    let (status, body) = fetch(with_session(state(gate, hurried)), CANDLES).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE);
    assert_eq!(body["error"]["code"], "span_too_large");
}
