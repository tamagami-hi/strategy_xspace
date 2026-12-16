use super::*;
use crate::gate::Gate;
use crate::http::router;
use crate::http::tests::{open, state};
use crate::limits::TARGETS;
use crate::stream_channel::{STREAM_TARGETS, StreamSettings, Streams, channel_of};
use axum::body::{Body, to_bytes};
use axum::http;
use serde_json::Value;
use ssp_core::feed::series::Row;
use std::time::Duration;
use tokio_stream::StreamExt;
use tower::ServiceExt;

const FROM: &str = "2026-09-01T09:15:00%2B05:30";
const TO: &str = "2026-09-01T09:15:20%2B05:30";

#[derive(Debug, PartialEq, Eq)]
struct Seen {
    name: String,
    id: Option<String>,
    data: Value,
}

fn parsed(text: &str) -> Vec<Seen> {
    text.split("\n\n")
        .filter(|block| !block.trim().is_empty())
        .map(|block| {
            let field = |prefix: &str| {
                block
                    .lines()
                    .find_map(|line| line.strip_prefix(prefix))
                    .map(str::to_string)
            };
            Seen {
                name: field("event: ").unwrap(),
                id: field("id: "),
                data: serde_json::from_str(&field("data: ").unwrap()).unwrap(),
            }
        })
        .collect()
}

async fn events(
    state: FeedState,
    path: &str,
    last: Option<&str>,
) -> (StatusCode, Vec<Seen>, Value) {
    let mut request = http::Request::get(path);
    if let Some(last) = last {
        request = request.header(LAST_EVENT_ID, last);
    }
    let response = router(state)
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    if status != StatusCode::OK {
        return (status, Vec::new(), serde_json::from_slice(&bytes).unwrap());
    }
    (
        status,
        parsed(std::str::from_utf8(&bytes).unwrap()),
        Value::Null,
    )
}

fn spot_path() -> String {
    format!("/api/feed/v1/stream?key=IDX:NSE:NIFTY&fields=spot_price&from={FROM}&to={TO}")
}

#[tokio::test]
async fn frames_arrive_in_order_a_gap_is_sent_and_end_closes_the_range() {
    let (status, seen, _) = events(open(), &spot_path(), None).await;
    assert_eq!(status, StatusCode::OK);
    let names: Vec<&str> = seen.iter().map(|one| one.name.as_str()).collect();
    assert_eq!(names.last(), Some(&"end"));
    assert_eq!(seen.last().unwrap().data["reason"], "range");
    assert!(names.contains(&"gap"));
    let stamps: Vec<u64> = seen
        .iter()
        .filter(|one| one.name == "frame")
        .map(|one| one.id.as_ref().unwrap().parse().unwrap())
        .collect();
    assert!(stamps.len() > 3);
    assert!(stamps.windows(2).all(|pair| pair[0] < pair[1]));
    let frame = seen.iter().find(|one| one.name == "frame").unwrap();
    assert_eq!(frame.data["rows"][0]["key"], "IDX:NSE:NIFTY");
    let gap = seen.iter().find(|one| one.name == "gap").unwrap();
    assert!(gap.data["from_ts"].as_u64() < gap.data["to_ts"].as_u64());
}

#[tokio::test]
async fn last_event_id_resumes_with_no_frame_lost_or_repeated() {
    let (_, whole, _) = events(open(), &spot_path(), None).await;
    let ids: Vec<&str> = whole.iter().filter_map(|one| one.id.as_deref()).collect();
    let cut = ids[2];
    let (_, rest, _) = events(open(), &spot_path(), Some(cut)).await;
    let after: Vec<&str> = rest.iter().filter_map(|one| one.id.as_deref()).collect();
    assert_eq!(after, ids[3..]);
    assert_eq!(rest.last().unwrap().name, "end");
    let (status, _, body) = events(open(), &spot_path(), Some("nothing")).await;
    assert_eq!(status, StatusCode::BAD_REQUEST);
    assert_eq!(body["error"]["code"], "bad_request");
}

#[test]
fn a_resume_reads_only_what_is_left_and_a_second_before_the_range_changes_nothing() {
    let range = Range {
        from_ms: 2_000,
        to_ms: 9_000,
        allow_untrusted: false,
    };
    assert_eq!(remaining(range, 0), range);
    assert_eq!(remaining(range, 1_999), range);
    assert_eq!(remaining(range, 5_000).from_ms, 5_001);
    assert_eq!(seen_second(range, 0), None);
    assert_eq!(seen_second(range, 1_999), None);
    assert_eq!(seen_second(range, 5_500), Some(5));
}

#[tokio::test]
async fn a_gap_across_the_resume_point_is_still_sent() {
    let (_, whole, _) = events(open(), &spot_path(), None).await;
    let gap = whole.iter().position(|one| one.name == "gap").unwrap();
    let before = whole[..gap].iter().rev().find_map(|one| one.id.as_deref());
    let (_, rest, _) = events(open(), &spot_path(), before).await;
    assert_eq!(rest, whole[gap..]);
}

#[tokio::test]
async fn a_resume_past_the_last_frame_ends_at_once_with_the_range_delivered() {
    let (_, whole, _) = events(open(), &spot_path(), None).await;
    let last = whole.iter().rev().find_map(|one| one.id.as_deref());
    for resume in [last.unwrap(), "9999999999999"] {
        let (status, rest, _) = events(open(), &spot_path(), Some(resume)).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(rest, whole[whole.len() - 1..]);
    }
}

#[tokio::test]
async fn a_chain_stream_resumes_with_no_frame_lost_or_repeated() {
    let path = "/api/feed/v1/stream?underlying=NIFTY&strikes=atm%C2%B11&from=2026-10-29T09:15:00%2B05:30&to=2026-10-29T09:16:00%2B05:30";
    let (_, whole, _) = events(open(), path, None).await;
    let first = whole.iter().find_map(|one| one.id.as_deref());
    let (_, rest, _) = events(open(), path, first).await;
    assert_eq!(rest, whole[1..]);
}

#[tokio::test]
async fn an_underlyings_stream_carries_the_chain_of_each_second() {
    let path = "/api/feed/v1/stream?underlying=NIFTY&strikes=atm%C2%B11&from=2026-10-29T09:15:00%2B05:30&to=2026-10-29T09:16:00%2B05:30";
    let (status, seen, _) = events(open(), path, None).await;
    assert_eq!(status, StatusCode::OK);
    let frames: Vec<&Seen> = seen.iter().filter(|one| one.name == "frame").collect();
    assert_eq!(frames.len(), 3);
    assert_eq!(frames[0].data["strikes"].as_array().unwrap().len(), 3);
    assert!(frames[0].data["strikes"][1]["ce"]["oi"].as_u64().is_some());
    assert_eq!(seen.last().unwrap().data["reason"], "range");
}

#[tokio::test]
async fn a_frame_with_no_spot_keeps_its_place_with_no_strikes_to_centre() {
    let path =
        format!("/api/feed/v1/stream?underlying=NIFTY&strikes=atm%C2%B11&from={FROM}&to={TO}");
    let (_, seen, _) = events(open(), &path, None).await;
    let frames: Vec<&Seen> = seen.iter().filter(|one| one.name == "frame").collect();
    let blank = frames
        .iter()
        .find(|one| one.data.get("spot_paise").is_none())
        .unwrap();
    assert_eq!(blank.data["strikes"], json!([]));
    assert!(
        frames
            .iter()
            .any(|one| one.data["strikes"].as_array().unwrap().len() == 3)
    );
}

#[tokio::test]
async fn what_cannot_stream_is_refused_before_the_stream_opens() {
    for (path, status, code) in [
        (
            format!("/api/feed/v1/stream?key=IDX:NSE:NIFTY&from={FROM}&to={TO}"),
            StatusCode::BAD_REQUEST,
            "bad_request",
        ),
        (
            format!("/api/feed/v1/stream?from={FROM}&to={TO}"),
            StatusCode::BAD_REQUEST,
            "bad_request",
        ),
        (
            format!("/api/feed/v1/stream?security_id=1&fields=spot_price&from={FROM}&to={TO}"),
            StatusCode::BAD_REQUEST,
            "bad_request",
        ),
        (
            format!("/api/feed/v1/stream?key=1&fields=spot_price&from={FROM}&to={TO}"),
            StatusCode::BAD_REQUEST,
            "key_malformed",
        ),
        (
            "/api/feed/v1/stream?underlying=NIFTY&from=2026-10-30T09:15:00%2B05:30&to=2026-10-30T10:00:00%2B05:30"
                .to_string(),
            StatusCode::NOT_FOUND,
            "no_data",
        ),
        (
            "/api/feed/v1/stream?underlying=NIFTY&from=2026-08-27T09:15:00%2B05:30&to=2026-08-27T10:00:00%2B05:30"
                .to_string(),
            StatusCode::CONFLICT,
            "axis_untrusted",
        ),
    ] {
        let (found, _, body) = events(open(), &path, None).await;
        assert_eq!(found, status, "{path}");
        assert_eq!(body["error"]["code"], code, "{path}");
    }
}

fn tight() -> FeedState {
    let mut tight = open();
    tight.streams = Streams::new(StreamSettings {
        buffer: 1,
        stall: Duration::from_millis(10),
        per_token: 1,
        total: 2,
        ..STREAM_TARGETS
    });
    tight
}

fn with_streams(settings: StreamSettings) -> FeedState {
    let mut served = open();
    served.streams = Streams::new(settings);
    served
}

#[tokio::test]
async fn a_consumer_that_reads_nothing_leaves_no_more_than_the_buffers_bytes() {
    let room = 256;
    let served = with_streams(StreamSettings {
        buffer_bytes: room,
        stall: Duration::from_millis(10),
        ..STREAM_TARGETS
    });
    let request = http::Request::get(spot_path()).body(Body::empty()).unwrap();
    let response = router(served).oneshot(request).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    let seen = parsed(std::str::from_utf8(&bytes).unwrap());
    assert_eq!(seen.last().unwrap().data["code"], "too_slow");
    let buffered: usize = seen[..seen.len() - 1]
        .iter()
        .map(|one| one.data.to_string().len())
        .sum();
    assert!(buffered > 0 && buffered <= room, "{buffered}");
}

#[tokio::test]
async fn a_stream_read_in_the_smallest_pages_sends_the_same_events() {
    let whole = events(open(), &spot_path(), None).await;
    let served = with_streams(StreamSettings {
        page_bytes: 1,
        ..STREAM_TARGETS
    });
    let paged = events(served, &spot_path(), None).await;
    assert_eq!(paged.1, whole.1);
}

fn rows_at(stamps: &[u64]) -> Vec<Row> {
    stamps
        .iter()
        .map(|timestamp_ms| Row {
            timestamp_ms: *timestamp_ms,
            instrument: 0,
            values: Vec::new(),
        })
        .collect()
}

#[test]
fn a_page_cut_inside_a_second_keeps_that_second_for_the_next_page() {
    let mut cut = Read {
        rows: rows_at(&[1_000, 1_000, 2_000, 2_000, 3_000]),
        next: Some(Position {
            timestamp_ms: 3_000,
            instrument: 0,
        }),
        ..Read::default()
    };
    let resume = whole_seconds(&mut cut).unwrap();
    assert_eq!(cut.rows, rows_at(&[1_000, 1_000, 2_000, 2_000]));
    assert_eq!(resume.timestamp_ms, 2_000);
    assert_eq!(resume.instrument, usize::MAX);
    let mut last = Read {
        rows: rows_at(&[1_000, 2_000]),
        ..Read::default()
    };
    assert_eq!(whole_seconds(&mut last), None);
    assert_eq!(last.rows.len(), 2);
}

#[test]
fn a_ticket_outlives_the_consumer_until_its_reader_stops() {
    let streams = Streams::new(StreamSettings {
        total: 1,
        ..STREAM_TARGETS
    });
    let ticket = streams.admit("one").unwrap();
    let (writer, events) = channel_of(&streams, ticket, None);
    drop(events);
    assert!(streams.admit("one").is_none());
    drop(writer);
    assert!(streams.admit("one").is_some());
}

#[tokio::test]
async fn a_consumer_that_stops_reading_gets_too_slow_and_the_others_carry_on() {
    let slow = tight();
    let request = http::Request::get(spot_path()).body(Body::empty()).unwrap();
    let response = router(slow.clone()).oneshot(request).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    let mut body = response.into_body().into_data_stream();
    let mut text = String::new();
    while let Some(chunk) = body.next().await {
        text.push_str(std::str::from_utf8(&chunk.unwrap()).unwrap());
    }
    let seen = parsed(&text);
    let last = seen.last().unwrap();
    assert_eq!(last.name, "error");
    assert_eq!(last.data["code"], "too_slow");
    assert!(seen.iter().all(|one| one.name != "end"));
    let (status, others, _) = events(open(), &spot_path(), None).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(others.last().unwrap().name, "end");
}

#[tokio::test]
async fn a_token_past_its_streams_answers_too_many_streams_until_one_closes() {
    let limited = tight();
    let request = http::Request::get(spot_path()).body(Body::empty()).unwrap();
    let held = router(limited.clone()).oneshot(request).await.unwrap();
    let (status, _, body) = events(limited.clone(), &spot_path(), None).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body["error"]["code"], "too_many_streams");
    drop(held);
    for _ in 0..500 {
        if events(limited.clone(), &spot_path(), None).await.0 == StatusCode::OK {
            return;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    panic!("the stream's ticket was never given back");
}

#[test]
fn the_limit_is_per_token_and_in_all() {
    let streams = Streams::new(StreamSettings {
        total: 2,
        per_token: 1,
        ..STREAM_TARGETS
    });
    let first = streams.admit("one");
    assert!(first.is_some());
    assert!(streams.admit("one").is_none());
    let second = streams.admit("two");
    assert!(second.is_some());
    assert!(streams.admit("three").is_none());
    drop(second);
    assert!(streams.admit("three").is_some());
}

#[tokio::test]
async fn at_shutdown_an_open_stream_ends_with_its_reason() {
    let closing = open();
    closing.streams.close();
    let (status, seen, _) = events(closing, &spot_path(), None).await;
    assert_eq!(status, StatusCode::OK);
    let last = seen.last().unwrap();
    assert_eq!(last.name, "end");
    assert_eq!(last.data["reason"], "shutdown");
}

#[tokio::test]
async fn a_data_route_without_a_token_is_refused_before_any_stream() {
    let closed = state(Gate::Closed, TARGETS);
    let (status, _, body) = events(closed, &spot_path(), None).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    assert_eq!(body["error"]["code"], "access_required");
}
