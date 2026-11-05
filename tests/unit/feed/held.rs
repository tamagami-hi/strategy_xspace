use super::*;
use crate::gate::Gate;
use crate::http::tests::{fetch, state};
use crate::http::{blocking, router};
use crate::limits::{LimitSettings, TARGETS};
use axum::Router;
use axum::body::{Body, to_bytes};
use axum::extract::RawQuery;
use axum::http::{self, StatusCode};
use axum::middleware::from_fn_with_state;
use axum::routing::get;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;
use tokio::sync::Semaphore;
use tower::ServiceExt;

const WHOLE_DAY: &str = "from=2026-09-01T00:00:00%2B05:30&to=2026-09-01T23:59:59%2B05:30";
const ONE_MINUTE: &str = "from=2026-09-01T09:15:00%2B05:30&to=2026-09-01T09:16:00%2B05:30";

fn ids(count: usize) -> String {
    vec!["1"; count].join(",")
}

fn maximal() -> String {
    format!(
        "/api/feed/v1/seconds?security_id={}&fields=spot_price&{WHOLE_DAY}",
        ids(50)
    )
}

fn small() -> String {
    format!(
        "/api/feed/v1/seconds?security_id={}&fields=spot_price&{ONE_MINUTE}",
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
            if query.unwrap_or_default().matches(',').count() < 40 {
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
fn candles_weigh_by_their_bars_and_a_chain_or_a_listing_by_what_it_reads() {
    let weight = |path: &str| weight_of(&path.parse().unwrap());
    let most = TARGETS.shared_most;
    let month = "from=2026-10-01T09:15:00%2B05:30&to=2026-10-31T15:30:00%2B05:30";
    let of = |count, frame| format!("/candles?key={}&timeframe={frame}&{month}", ids(count));
    assert!(weight(&of(20, "1m")) > most);
    assert!(weight(&of(1, "1m")) <= most);
    assert!(weight(&of(20, "1d")) <= most);
    assert!(weight("/chain?underlying=NIFTY") <= most);
    assert!(weight("/snapshot?key=1&fields=ltp") <= most);
    assert_eq!(weight("/days?source=stocks"), 0);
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
