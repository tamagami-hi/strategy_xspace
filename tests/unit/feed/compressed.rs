use super::*;
use crate::http::tests::{open, with_session};
use axum::body::{Body, to_bytes};
use flate2::read::GzDecoder;
use ssp_core::feed::candle_files::CandleFiles;
use std::io::Read;
use std::path::Path;
use tokio_stream::StreamExt;
use tower::ServiceExt;

const DERIVED: &str = "/api/feed/v1/candles?key=IDX:NSE:NIFTY&timeframe=1m&from=2026-10-29T09:15:00%2B05:30&to=2026-10-29T15:30:00%2B05:30&source=derived";
const FILES: &str = "/api/feed/v1/candles?key=IDX:NSE:NIFTY&timeframe=1m&from=2026-10-29T09:15:00%2B05:30&to=2026-10-29T15:30:00%2B05:30";
const STREAM: &str = "/api/feed/v1/stream?key=IDX:NSE:NIFTY&fields=spot_price&from=2026-09-01T09:15:00%2B05:30&to=2026-09-01T09:15:20%2B05:30";

fn served() -> FeedState {
    let mut state = with_session(open());
    state.candles = Some(Arc::new(CandleFiles {
        root: Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/OHLC"),
    }));
    state
}

async fn asked(path: &str, headers: &[(&str, &str)]) -> Response {
    let mut request = Request::get(path);
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    router(served())
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap()
}

async fn body_of(response: Response) -> Vec<u8> {
    to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap()
        .to_vec()
}

fn gunzipped(bytes: &[u8]) -> Vec<u8> {
    let mut plain = Vec::new();
    GzDecoder::new(bytes).read_to_end(&mut plain).unwrap();
    plain
}

fn without_id(bytes: &[u8], accept: &str) -> Vec<u8> {
    if accept != "json" {
        return bytes.to_vec();
    }
    let mut value: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    value["meta"]["request_id"] = serde_json::Value::Null;
    serde_json::to_vec(&value).unwrap()
}

#[tokio::test]
async fn json_csv_and_arrow_leave_gzipped_when_asked_and_unpack_to_the_plain_answer() {
    for path in [DERIVED, FILES] {
        for accept in ["json", "csv", "arrow"] {
            let path = format!("{path}&format={accept}");
            let path = path.as_str();
            let plain = asked(path, &[]).await;
            assert_eq!(plain.status(), StatusCode::OK, "{path} {accept}");
            assert!(plain.headers().get(header::CONTENT_ENCODING).is_none());
            let plain = body_of(plain).await;
            let packed = asked(path, &[("accept-encoding", "gzip")]).await;
            assert_eq!(
                packed.headers()[header::CONTENT_ENCODING],
                "gzip",
                "{path} {accept}"
            );
            let vary: Vec<&str> = packed
                .headers()
                .get_all(header::VARY)
                .iter()
                .flat_map(|value| value.to_str().unwrap().split(','))
                .map(str::trim)
                .collect();
            assert!(vary.contains(&"accept-encoding"), "{vary:?}");
            if path.contains("derived") {
                assert!(vary.contains(&"accept"), "{vary:?}");
            }
            let packed = gunzipped(&body_of(packed).await);
            assert_eq!(
                without_id(&packed, accept),
                without_id(&plain, accept),
                "{path} {accept}"
            );
        }
    }
}

#[tokio::test]
async fn a_weak_tag_still_answers_304_in_either_encoding() {
    let first = asked(DERIVED, &[("accept-encoding", "gzip")]).await;
    let tag = first.headers()[header::ETAG].to_str().unwrap().to_string();
    assert!(tag.starts_with("W/\""), "{tag}");
    for given in [tag.clone(), tag.trim_start_matches("W/").to_string()] {
        for encoding in ["gzip", "identity"] {
            let again = asked(
                DERIVED,
                &[("if-none-match", &given), ("accept-encoding", encoding)],
            )
            .await;
            assert_eq!(
                again.status(),
                StatusCode::NOT_MODIFIED,
                "{given} {encoding}"
            );
        }
    }
    let listed = format!("\"other\", {tag}");
    let again = asked(DERIVED, &[("if-none-match", &listed)]).await;
    assert_eq!(again.status(), StatusCode::NOT_MODIFIED);
}

#[tokio::test]
async fn the_stream_is_never_compressed_and_its_first_event_comes_before_its_last() {
    let response = asked(STREAM, &[("accept-encoding", "gzip")]).await;
    assert_eq!(response.status(), StatusCode::OK);
    assert!(response.headers().get(header::CONTENT_ENCODING).is_none());
    let mut chunks = response.into_body().into_data_stream();
    let first = chunks.next().await.unwrap().unwrap();
    let text = std::str::from_utf8(&first).unwrap().to_string();
    assert!(text.starts_with("event: "), "{text}");
    assert!(
        !text.contains("event: end"),
        "the first event came alone: {text}"
    );
    let mut rest = String::new();
    while let Some(chunk) = chunks.next().await {
        rest.push_str(std::str::from_utf8(&chunk.unwrap()).unwrap());
    }
    assert!(rest.contains("event: end"));
}
