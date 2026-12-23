use crate::format::ARROW_TYPE;
use crate::gate::Gate;
use crate::http::tests::{fetch, open, state, with_session};
use crate::http::{FeedState, router};
use crate::limits::{LimitSettings, TARGETS};
use arrow::array::Float64Array;
use arrow::array::{Array, Int64Array, StringArray, UInt64Array};
use arrow::ipc::reader::StreamReader;
use arrow::record_batch::RecordBatch;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode, header};
use serde_json::{Value, json};
use ssp_core::feed::candle_files::CandleFiles;
use std::io::Cursor;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;
use tower::ServiceExt;

const BLANKS: &str = "/api/feed/v1/seconds?key=IDX:NSE:NIFTY&fields=spot_price&from=2026-09-01&to=2026-09-01T23:59:59%2B05:30&allow_untrusted=1";
const CANDLES: &str = "/api/feed/v1/candles?key=IDX:NSE:NIFTY&timeframe=1m&from=2026-10-29T09:15:00%2B05:30&to=2026-10-29T15:30:00%2B05:30&source=derived";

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
    assert!(batch.column_by_name("security_id").is_none());
    assert!(json.get("security_id").is_none());
    let keys = batch.column_by_name("key").unwrap();
    let keys = keys.as_any().downcast_ref::<StringArray>().unwrap();
    assert_eq!(json!(keys.value(row)), json["key"]);
}

#[tokio::test]
async fn a_candle_page_ends_at_the_pages_bytes_and_its_cursor_goes_on() {
    let days = "/api/feed/v1/candles?key=IDX:NSE:NIFTY&timeframe=1d&from=2026-08-27T09:15:00%2B05:30&to=2026-10-30T15:30:00%2B05:30&source=derived&allow_untrusted=1";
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
        assert_eq!(cells[3], written);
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
async fn a_late_derived_page_ends_after_its_day_and_says_time() {
    let gate = Gate::Development("consumer".to_string());
    let hurried = LimitSettings {
        page_time: Duration::ZERO,
        ..TARGETS
    };
    let days = "/api/feed/v1/candles?key=IDX:NSE:NIFTY&timeframe=1d&from=2026-08-27T09:15:00%2B05:30&to=2026-10-30T15:30:00%2B05:30&source=derived&allow_untrusted=1";
    let (status, body) = fetch(with_session(state(gate, hurried)), days).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["meta"]["truncated_at"], "time");
    assert!(body["meta"]["next_cursor"].is_string());
}

const NIFTY_DAY: &str = "/api/feed/v1/candles?key=IDX:NSE:NIFTY&timeframe=1m&from=2026-10-29T09:15:00%2B05:30&to=2026-10-29T15:30:00%2B05:30";
const TWO_DAYS: &str = "/api/feed/v1/candles?key=IDX:NSE:NIFTY&key=IDX:NSE:INDIAVIX&timeframe=1m&from=2018-03-01&to=2018-03-03";
const OPTION: &str = "/api/feed/v1/candles?key=OPT:NFO:NIFTY:2026-11-03:2420000:CE&key=IDX:NSE:NIFTY&timeframe=1m&from=2026-10-29&to=2026-10-30&greeks=1";

fn candle_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/OHLC")
}

fn with_files(state: FeedState) -> FeedState {
    let mut held = with_session(state);
    held.candles = Some(Arc::new(CandleFiles {
        root: candle_root(),
    }));
    held
}

fn files() -> FeedState {
    with_files(open())
}

fn limited(settings: LimitSettings) -> FeedState {
    let unrated = LimitSettings {
        rate_per_second: 1e9,
        burst: 1e9,
        ..settings
    };
    with_files(state(Gate::Development("consumer".to_string()), unrated))
}

async fn joined(state: FeedState, path: &str) -> (Vec<Value>, Vec<Value>) {
    let (mut rows, mut metas) = (Vec::new(), Vec::new());
    let mut next = path.to_string();
    loop {
        let (status, body) = fetch(state.clone(), &next).await;
        assert_eq!(status, StatusCode::OK, "{body}");
        rows.extend(body["data"].as_array().unwrap().clone());
        metas.push(body["meta"].clone());
        let Some(cursor) = body["meta"]["next_cursor"].as_str() else {
            return (rows, metas);
        };
        next = format!("{path}&cursor={cursor}");
    }
}

#[tokio::test]
async fn no_source_answers_the_candle_files_where_it_once_answered_422() {
    let (status, unset) = fetch(with_session(open()), NIFTY_DAY).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(unset["error"]["code"], "unconfigured");
    let (status, body) = fetch(files(), NIFTY_DAY).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["meta"]["source"], "candles");
    assert_eq!(body["meta"]["origin"], Value::Null);
    assert_eq!(body["meta"]["refused_frames"], 0);
    let rows = body["data"].as_array().unwrap();
    let expected = CandleFiles {
        root: candle_root(),
    }
    .rows(
        &[ssp_core::instrument::InstrumentKey::parse("IDX:NSE:NIFTY").unwrap()],
        time::macros::date!(2026 - 10 - 29),
        ssp_core::feed::candle_bars::FileFrame::Minute,
        &[],
        &mut ssp_core::feed::candle_years::Years::default(),
    )
    .unwrap();
    assert_eq!(rows.len(), expected.rows.len());
    for (row, held) in rows.iter().zip(&expected.rows) {
        assert_eq!(row["ts_open"], held.ts_open_ms);
        assert_eq!(row["ts_close"], held.ts_open_ms + 60_000);
        assert_eq!(row["open_paise"], held.open);
        assert_eq!(row["close_paise"], held.close);
        assert_eq!(row["gapped"], 0);
        assert_eq!(row["partial"], 0);
        assert_eq!(row["key"], "IDX:NSE:NIFTY");
        assert!(row.get("oi").is_none());
    }
}

#[tokio::test]
async fn a_candle_closed_at_to_is_answered_and_the_next_is_not() {
    let path = "/api/feed/v1/candles?key=IDX:NSE:NIFTY&timeframe=1m&from=2026-10-29T09:15:00%2B05:30&to=2026-10-29T09:20:00%2B05:30";
    let (_, body) = fetch(files(), path).await;
    let rows = body["data"].as_array().unwrap();
    let last = rows.last().unwrap();
    assert_eq!(last["ts_close"], 1_793_245_800_000u64);
    assert!(
        rows.iter()
            .all(|row| row["ts_close"].as_u64().unwrap() <= 1_793_245_800_000)
    );
}

#[tokio::test]
async fn the_pages_join_to_the_whole_for_both_sources() {
    let derived = "/api/feed/v1/candles?key=IDX:NSE:NIFTY&key=IDX:NSE:INDIAVIX&timeframe=1d&from=2026-08-27T09:15:00%2B05:30&to=2026-10-30T15:30:00%2B05:30&source=derived&allow_untrusted=1";
    for path in [TWO_DAYS, derived] {
        let (whole, metas) = joined(files(), path).await;
        assert_eq!(metas.len(), 1, "{path}");
        assert!(whole.len() > 2, "{path}");
        let tiny = limited(LimitSettings {
            page_bytes: 1,
            ..TARGETS
        });
        let (paged, metas) = joined(tiny, path).await;
        assert_eq!(paged, whole, "{path}");
        assert!(metas.len() >= whole.len());
        assert!(
            metas
                .iter()
                .rev()
                .skip(1)
                .all(|meta| meta["truncated_at"] == "limit")
        );
    }
}

#[tokio::test]
async fn a_page_past_its_time_ends_after_its_day_and_the_pages_still_join() {
    let (whole, _) = joined(files(), TWO_DAYS).await;
    let hurried = limited(LimitSettings {
        page_time: Duration::ZERO,
        ..TARGETS
    });
    let (status, first) = fetch(hurried.clone(), TWO_DAYS).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(first["meta"]["truncated_at"], "time");
    let (paged, _) = joined(hurried, TWO_DAYS).await;
    assert_eq!(paged, whole);
}

#[tokio::test]
async fn a_range_with_nothing_in_it_ends_with_no_cursor() {
    let path = "/api/feed/v1/candles?key=IDX:NSE:NIFTY&timeframe=1m&from=2026-10-30&to=2026-10-31";
    let (status, body) = fetch(files(), path).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"], json!([]));
    assert_eq!(body["meta"]["next_cursor"], Value::Null);
}

#[tokio::test]
async fn json_csv_and_arrow_hold_the_same_candles_greeks_included() {
    let (status, body) = fetch(files(), OPTION).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let rows = body["data"].as_array().unwrap();
    assert!(rows.iter().any(|row| row.get("iv").is_some()));
    assert!(rows.iter().any(|row| row.get("iv").is_none()));
    let (_, arrow) = bytes_of(files(), &format!("{OPTION}&format=arrow"), None).await;
    let batch = batch_of(arrow);
    assert_eq!(batch.num_rows(), rows.len());
    let ivs = batch.column_by_name("iv").unwrap();
    let ivs = ivs.as_any().downcast_ref::<Float64Array>().unwrap();
    let (_, csv) = bytes_of(files(), &format!("{OPTION}&format=csv"), None).await;
    let csv = String::from_utf8(csv).unwrap();
    let header: Vec<&str> = csv.lines().next().unwrap().split(',').collect();
    let iv_at = header.iter().position(|name| *name == "iv").unwrap();
    for (at, (row, line)) in rows.iter().zip(csv.lines().skip(1)).enumerate() {
        assert_identity(&batch, at, row);
        assert_eq!(json!(unsigned(&batch, "ts_open", at)), row["ts_open"]);
        assert_eq!(json!(signed(&batch, "close_paise", at)), row["close_paise"]);
        assert_eq!(
            unsigned(&batch, "oi", at),
            row.get("oi").and_then(Value::as_u64)
        );
        let iv = ivs.is_valid(at).then(|| ivs.value(at));
        assert_eq!(iv, row.get("iv").and_then(Value::as_f64));
        let cell = line.split(',').nth(iv_at).unwrap();
        assert_eq!(cell.parse::<f64>().ok(), iv);
        if let Some(iv) = iv {
            assert!(iv < 5.0, "iv is a fraction, not a percent: {iv}");
        }
    }
}

#[tokio::test]
async fn an_answer_from_the_files_is_never_cached_and_a_derived_one_still_is() {
    let from_files = Request::get(NIFTY_DAY)
        .header(header::IF_NONE_MATCH, "*")
        .body(Body::empty())
        .unwrap();
    let response = router(files()).oneshot(from_files).await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    assert_eq!(response.headers()[header::CACHE_CONTROL], "no-store");
    assert!(response.headers().get(header::ETAG).is_none());
    let plain = Request::get(CANDLES).body(Body::empty()).unwrap();
    let response = router(files()).oneshot(plain).await.unwrap();
    let tag = response.headers()[header::ETAG].clone();
    let again = Request::get(CANDLES)
        .header(header::IF_NONE_MATCH, tag)
        .body(Body::empty())
        .unwrap();
    let response = router(files()).oneshot(again).await.unwrap();
    assert_eq!(response.status(), StatusCode::NOT_MODIFIED);
}

#[tokio::test]
async fn too_many_keys_an_origin_beside_the_files_and_an_unknown_source_are_refused() {
    let many: String = (0..101)
        .map(|at| format!("&key=EQ:NSE:STOCK{at}"))
        .collect();
    let path = format!("/api/feed/v1/candles?timeframe=1m&from=2024-03-28&to=2024-03-29{many}");
    let (status, body) = fetch(files(), &path).await;
    assert_eq!(status, StatusCode::PAYLOAD_TOO_LARGE, "{body}");
    let (status, body) = fetch(files(), &format!("{NIFTY_DAY}&origin=index_fno")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(
        body["error"]["message"],
        "origin chooses among archived seconds"
    );
    let (status, _) = fetch(files(), &format!("{NIFTY_DAY}&source=ticks")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    let (status, _) = fetch(files(), &format!("{CANDLES}&greeks=1")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn a_day_candle_is_known_only_from_the_next_midnight() {
    let at = |to: &str| {
        format!("/api/feed/v1/candles?key=IDX:BSE:SENSEX&timeframe=1d&from=2024-03-27&to={to}")
    };
    let (status, before) = fetch(files(), &at("2024-03-28T15:30:00%2B05:30")).await;
    assert_eq!(status, StatusCode::OK, "{before}");
    assert_eq!(before["data"], json!([]));
    let (_, after) = fetch(files(), &at("2024-03-29")).await;
    let rows = after["data"].as_array().unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0]["built"], 1);
    assert!(rows[0].get("gapped").is_none());
    let (_, five) = fetch(files(), &at("2024-03-29").replace("1d", "5m")).await;
    assert_eq!(five["data"].as_array().unwrap().len(), 75);
}

#[tokio::test]
async fn day_candles_name_the_year_files_they_came_from() {
    let mut state = files();
    state.candles = Some(Arc::new(CandleFiles {
        root: candle_root().with_file_name("YEAR"),
    }));
    let at = |frame: &str| {
        format!(
            "/api/feed/v1/candles?key=IDX:NSE:NIFTY&timeframe={frame}&from=2024-12-30&to=2025-01-04"
        )
    };
    let (status, days) = fetch(state.clone(), &at("1d")).await;
    assert_eq!(status, StatusCode::OK, "{days}");
    assert_eq!(
        days["meta"]["day_files"],
        json!(["fyers 1D", "fyers 1D+1MIN"])
    );
    let rows = days["data"].as_array().unwrap();
    assert_eq!(rows.len(), 3);
    assert!(rows.iter().all(|row| row["built"] == 0));
    let (_, minutes) = fetch(state, &at("1m")).await;
    assert!(minutes["meta"].get("day_files").is_none());
}
