use super::*;
use crate::gate::Gate;
use crate::http::tests::{fetch, state};
use crate::http::{blocking, router};
use crate::limits::{LimitSettings, TARGETS};
use axum::Extension;
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::RawQuery;
use axum::http::{self, StatusCode, header};
use axum::middleware::from_fn_with_state;
use axum::routing::get;
use std::future::poll_fn;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use tokio::sync::Semaphore;
use tower::ServiceExt;

const WHOLE_DAY: &str = "from=2026-09-01T00:00:00%2B05:30&to=2026-09-01T23:59:59%2B05:30";
const ONE_MINUTE: &str = "from=2026-09-01T09:15:00%2B05:30&to=2026-09-01T09:16:00%2B05:30";

fn ids(count: usize) -> String {
    vec!["IDX:NSE:NIFTY"; count].join("&key=")
}

fn maximal() -> String {
    format!(
        "/api/feed/v1/seconds?key={}&fields=spot_price&{WHOLE_DAY}",
        ids(50)
    )
}

fn small() -> String {
    format!(
        "/api/feed/v1/seconds?key={}&fields=spot_price&{ONE_MINUTE}",
        ids(1)
    )
}

fn feed_with(settings: LimitSettings) -> FeedState {
    state(Gate::Development("consumer".to_string()), settings)
}

#[derive(Default)]
struct Seen {
    running: AtomicUsize,
    peak: AtomicUsize,
}

impl Seen {
    fn enter(&self) {
        let running = self.running.fetch_add(1, Ordering::SeqCst) + 1;
        self.peak.fetch_max(running, Ordering::SeqCst);
    }

    fn leave(&self) {
        self.running.fetch_sub(1, Ordering::SeqCst);
    }

    fn peak(&self) -> usize {
        self.peak.load(Ordering::SeqCst)
    }
}

fn watched(served: FeedState, seen: Arc<Seen>, open: Arc<Semaphore>) -> Router {
    let page = get(move |RawQuery(query): RawQuery| {
        let (seen, open) = (Arc::clone(&seen), Arc::clone(&open));
        async move {
            if query.unwrap_or_default().matches("key=").count() < 40 {
                return StatusCode::OK;
            }
            seen.enter();
            let entered = open.acquire().await;
            seen.leave();
            drop(entered);
            StatusCode::OK
        }
    });
    let api = Router::new()
        .route("/seconds", page)
        .layer(from_fn_with_state(served.clone(), held));
    Router::new().nest("/api/feed/v1", api).with_state(served)
}

async fn status_of(app: Router, path: String) -> StatusCode {
    let request = http::Request::get(path).body(Body::empty()).unwrap();
    app.oneshot(request).await.unwrap().status()
}

async fn until(what: impl Fn() -> bool) {
    for _ in 0..500 {
        if what() {
            return;
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    panic!("it never happened");
}

#[tokio::test]
async fn more_maximal_requests_than_fit_never_run_together_while_small_ones_pass() {
    let served = feed_with(LimitSettings {
        wait: Duration::from_secs(30),
        ..TARGETS
    });
    let (seen, open) = (Arc::new(Seen::default()), Arc::new(Semaphore::new(0)));
    let app = watched(served, Arc::clone(&seen), Arc::clone(&open));
    let queued: Vec<_> = (0..12)
        .map(|_| tokio::spawn(status_of(app.clone(), maximal())))
        .collect();
    until(|| seen.peak() >= 1).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(seen.peak(), 1, "maximal requests ran together");
    for _ in 0..16 {
        let passed = tokio::time::timeout(Duration::from_secs(5), status_of(app.clone(), small()));
        assert_eq!(passed.await.ok(), Some(StatusCode::OK));
    }
    open.add_permits(queued.len());
    for one in queued {
        assert_eq!(one.await.unwrap(), StatusCode::OK);
    }
    assert_eq!(seen.peak(), 1, "maximal requests ran together");
}

fn impatient() -> FeedState {
    feed_with(LimitSettings {
        wait: Duration::from_millis(20),
        ..TARGETS
    })
}

#[tokio::test]
async fn a_maximal_request_past_the_wait_answers_429_while_a_small_one_is_read() {
    let served = impatient();
    let taken = served.limits.hold(usize::MAX).await;
    assert!(taken.is_some());
    let (status, body) = fetch(served.clone(), &maximal()).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body["error"]["code"], "rate_limited");
    let (status, _) = fetch(served.clone(), &small()).await;
    assert_eq!(status, StatusCode::OK);
    drop(taken);
    let (status, _) = fetch(served, &maximal()).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn an_answer_keeps_its_hold_until_its_body_is_gone() {
    let served = impatient();
    let asked = http::Request::get(maximal()).body(Body::empty()).unwrap();
    let unread = router(served.clone()).oneshot(asked).await.unwrap();
    assert_eq!(unread.status(), StatusCode::OK);
    let (status, _) = fetch(served.clone(), &maximal()).await;
    assert_eq!(status, StatusCode::TOO_MANY_REQUESTS);
    to_bytes(unread.into_body(), usize::MAX).await.unwrap();
    let (status, _) = fetch(served, &maximal()).await;
    assert_eq!(status, StatusCode::OK);
}

#[tokio::test]
async fn a_request_whose_client_left_keeps_its_hold_until_its_read_ends() {
    let served = impatient();
    let (finish, finished) = mpsc::channel::<()>();
    let finished = Arc::new(Mutex::new(finished));
    let started = Arc::new(Semaphore::new(0));
    let begun = Arc::clone(&started);
    let reading = get(move || {
        let (finished, begun) = (Arc::clone(&finished), Arc::clone(&begun));
        async move {
            begun.add_permits(1);
            blocking(move || {
                finished.lock().unwrap().recv().ok();
                Ok(StatusCode::OK)
            })
            .await
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
        }
    });
    let api = Router::new()
        .route("/seconds", reading)
        .layer(from_fn_with_state(served.clone(), held));
    let app: Router = Router::new()
        .nest("/api/feed/v1", api)
        .with_state(served.clone());
    let client = tokio::spawn(status_of(app.clone(), maximal()));
    drop(started.acquire().await.unwrap());
    client.abort();
    assert!(client.await.unwrap_err().is_cancelled());
    assert!(served.limits.hold(usize::MAX).await.is_none());
    finish.send(()).unwrap();
    until_held(&served).await;
}

async fn until_held(served: &FeedState) {
    for _ in 0..50 {
        if served.limits.hold(usize::MAX).await.is_some() {
            return;
        }
    }
    panic!("the hold was never released");
}

#[test]
fn candles_weigh_by_their_security_days_and_a_chain_or_a_listing_by_what_it_reads() {
    let weight = |path: &str| weight_of(&path.parse().unwrap());
    let most = TARGETS.shared_most;
    let month = "from=2026-10-01T09:15:00%2B05:30&to=2026-10-31T15:30:00%2B05:30";
    let of = |count, frame| {
        format!(
            "/candles?key={}&timeframe={frame}&{month}&source=derived",
            ids(count)
        )
    };
    assert!(weight(&of(20, "1m")) > most);
    assert!(weight(&of(1, "1m")) <= most);
    assert!(weight(&of(1, "1d")) <= most);
    assert!(weight("/chain?underlying=NIFTY") <= most);
    assert!(weight("/snapshot?key=IDX:NSE:NIFTY&fields=ltp") <= most);
    assert_eq!(weight("/days?source=stocks"), 0);
}

#[test]
fn only_the_key_parameter_is_weighed() {
    let weight = |path: &str| weight_of(&path.parse().unwrap());
    let many = vec!["1"; 50].join(",");
    let retired = weight(&format!(
        "/seconds?security_id={many}&fields=ltp&{WHOLE_DAY}"
    ));
    let keyed = weight(&format!("/seconds?key={}&fields=ltp&{WHOLE_DAY}", ids(50)));
    let comma = weight(&format!(
        "/seconds?key={}&fields=ltp&{WHOLE_DAY}",
        vec!["IDX:NSE:NIFTY"; 50].join(",")
    ));
    assert!(keyed > TARGETS.shared_most);
    assert!(retired <= TARGETS.shared_most);
    assert!(comma <= TARGETS.shared_most);
}

#[test]
fn a_page_of_many_securities_weighs_more_than_the_shared_most_and_a_short_one_less() {
    let weight = |path: &str| weight_of(&path.parse().unwrap());
    let most = TARGETS.shared_most;
    let of = |query: &str| format!("/seconds?{query}");
    assert!(weight(&of(&format!("key={}&fields=ltp&{WHOLE_DAY}", ids(50)))) > most);
    assert!(weight(&of(&format!("key={}&fields=depth&{WHOLE_DAY}", ids(1)))) > most);
    assert!(
        weight(&of(&format!(
            "key={}&fields=ltp,bid,ask&{WHOLE_DAY}",
            ids(1)
        ))) <= most
    );
    assert!(
        weight(&of(&format!(
            "key={}&fields=ltp,bid,ask&{ONE_MINUTE}",
            ids(50)
        ))) <= most
    );
}

#[test]
fn a_query_only_the_route_can_read_weighs_as_the_most_and_a_listing_still_nothing() {
    let weight = |path: String| weight_of(&path.parse().unwrap());
    let most = TARGETS.shared_most;
    let twice = "timeframe=x&timeframe=x";
    assert!(
        weight(format!(
            "/seconds?key={}&fields=depth&{WHOLE_DAY}&{twice}",
            ids(50)
        )) > most
    );
    assert!(
        weight(format!(
            "/candles?key={}&timeframe=1m&{WHOLE_DAY}&source=derived&fields=x&fields=x",
            ids(20)
        )) > most
    );
    assert!(weight(format!("/snapshot?key=1&fields=ltp&{twice}")) > most);
    assert!(weight(format!("/chain?underlying=NIFTY&{twice}")) > most);
    assert_eq!(weight(format!("/days?source=stocks&{twice}")), 0);
}

#[test]
fn a_candle_read_of_many_security_days_takes_the_large_lane_however_few_its_bars() {
    let weight = |path: String| weight_of(&path.parse().unwrap());
    let most = TARGETS.shared_most;
    let year = "from=2025-10-01T09:15:00%2B05:30&to=2026-10-31T15:30:00%2B05:30";
    let of = |count| {
        format!(
            "/candles?key={}&timeframe=1d&{year}&source=derived",
            ids(count)
        )
    };
    assert!(weight(of(20)) > most);
    assert!(weight(of(1)) > most);
    let week = "from=2026-10-01T09:15:00%2B05:30&to=2026-10-07T15:30:00%2B05:30";
    assert!(weight(format!("/candles?key=1&timeframe=1d&{week}&source=derived")) <= most);
    let files = format!("/candles?key={}&timeframe=1m&{year}", ids(100));
    assert_eq!(weight(files), 32 << 20);
}

fn reading_app(served: &FeedState, started: Arc<Semaphore>) -> Router {
    let reading = get(move |Extension(reading): Extension<Reading>| {
        let begun = Arc::clone(&started);
        async move {
            begun.add_permits(1);
            blocking(move || {
                for _ in 0..500 {
                    if reading.is_over() {
                        return Ok(StatusCode::OK);
                    }
                    std::thread::sleep(Duration::from_millis(2));
                }
                Ok(StatusCode::GATEWAY_TIMEOUT)
            })
            .await
            .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
        }
    });
    let api = Router::new()
        .route("/seconds", reading)
        .layer(from_fn_with_state(served.clone(), held));
    Router::new()
        .nest("/api/feed/v1", api)
        .with_state(served.clone())
}

#[tokio::test]
async fn a_read_is_told_to_stop_when_its_client_leaves_and_gives_back_its_hold() {
    let served = impatient();
    let started = Arc::new(Semaphore::new(0));
    let app = reading_app(&served, Arc::clone(&started));
    let client = tokio::spawn(status_of(app, maximal()));
    drop(started.acquire().await.unwrap());
    assert!(served.limits.hold(usize::MAX).await.is_none());
    client.abort();
    assert!(client.await.unwrap_err().is_cancelled());
    let released = tokio::time::timeout(Duration::from_millis(500), until_held(&served));
    assert!(released.await.is_ok(), "the read went on");
}

#[tokio::test]
async fn a_read_past_its_time_is_told_to_stop_with_its_client_still_there() {
    let served = feed_with(LimitSettings {
        page_time: Duration::from_millis(20),
        ..TARGETS
    });
    let app = reading_app(&served, Arc::new(Semaphore::new(0)));
    assert_eq!(status_of(app, maximal()).await, StatusCode::OK);
}

#[tokio::test]
async fn an_unread_small_answer_keeps_its_bodys_bytes_in_the_pool_until_it_is_gone() {
    let served = impatient();
    let most = TARGETS.shared_most;
    let asked = http::Request::get(small()).body(Body::empty()).unwrap();
    let unread = router(served.clone()).oneshot(asked).await.unwrap();
    assert_eq!(unread.status(), StatusCode::OK);
    let first = served.limits.hold(most).await;
    assert!(first.is_some());
    assert!(served.limits.hold(most).await.is_none());
    to_bytes(unread.into_body(), usize::MAX).await.unwrap();
    assert!(served.limits.hold(most).await.is_some());
}

#[tokio::test]
async fn a_revalidation_answers_304_while_the_large_lane_is_taken() {
    let served = impatient();
    let asked = http::Request::get(maximal()).body(Body::empty()).unwrap();
    let first = router(served.clone()).oneshot(asked).await.unwrap();
    let tag = first.headers()[header::ETAG].clone();
    drop(first);
    let taken = served.limits.hold(usize::MAX).await;
    assert!(taken.is_some());
    let again = http::Request::get(maximal())
        .header(header::IF_NONE_MATCH, tag)
        .body(Body::empty())
        .unwrap();
    let answer = router(served).oneshot(again).await.unwrap();
    assert_eq!(answer.status(), StatusCode::NOT_MODIFIED);
}

#[tokio::test]
async fn an_answer_goes_out_in_small_frames_and_is_not_over_until_its_last() {
    let sent: Vec<u8> = (0..3 * FRAME_BYTES + 1).map(|at| at as u8).collect();
    let mut held = Held {
        body: Body::from(sent.clone()),
        left: Bytes::new(),
        _lane: None,
    };
    assert_eq!(held.size_hint().exact(), Some(sent.len() as u64));
    let mut seen = Vec::new();
    while !held.is_end_stream() {
        let frame = poll_fn(|cx| Pin::new(&mut held).poll_frame(cx)).await;
        let data = frame.unwrap().unwrap().into_data().unwrap();
        assert!(data.len() <= FRAME_BYTES);
        seen.extend_from_slice(&data);
        let left = (sent.len() - seen.len()) as u64;
        assert_eq!(held.size_hint().exact(), Some(left));
    }
    assert_eq!(seen, sent);
}

#[test]
fn an_instrument_listing_reads_files_and_weighs_a_reader() {
    let weight = |path: &str| weight_of(&path.parse().unwrap());
    assert_eq!(
        weight("/instruments?underlying=NIFTY&date=2026-10-29"),
        16 << 20
    );
    assert_eq!(weight("/instruments?key=IDX:NSE:NIFTY"), 16 << 20);
}
