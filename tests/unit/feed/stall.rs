use super::*;
use crate::gate::Gate;
use crate::held::{Reading, held};
use crate::http::tests::state;
use crate::http::{FeedState, blocking};
use crate::limits::{LimitSettings, TARGETS};
use axum::body::Body;
use axum::http::StatusCode;
use axum::middleware::from_fn_with_state;
use axum::routing::{MethodRouter, get};
use axum::{Extension, Router};
use tokio::io::{AsyncReadExt, AsyncWriteExt, duplex};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use tokio::time::timeout;

const STALL: Duration = Duration::from_millis(30);
const PATIENCE: Duration = Duration::from_secs(5);
const LARGER_THAN_THE_SOCKETS: usize = 64 << 20;
const WHOLE_DAY: &str = "from=2026-09-01T00:00:00%2B05:30&to=2026-09-01T23:59:59%2B05:30";

#[tokio::test]
async fn a_write_nobody_takes_fails_once_it_has_stalled() {
    let (near, _far) = duplex(64);
    let mut watched = Watched::new(near, STALL);
    let written = timeout(PATIENCE, watched.write_all(&[0; 256])).await;
    let failure = written.map(|written| written.map_err(|error| error.kind()));
    assert_eq!(failure.ok(), Some(Err(io::ErrorKind::TimedOut)));
}

#[tokio::test]
async fn a_slow_reader_that_keeps_taking_bytes_is_not_cut_off() {
    let (near, mut far) = duplex(64);
    let reader = tokio::spawn(async move {
        let mut chunk = [0; 64];
        let mut taken = 0;
        while taken < 1024 {
            sleep(STALL / 3).await;
            taken += far.read(&mut chunk).await.unwrap();
        }
        taken
    });
    let mut watched = Watched::new(near, STALL);
    assert!(watched.write_all(&[0; 1024]).await.is_ok());
    assert_eq!(reader.await.unwrap(), 1024);
}

fn behind_the_hold(served: &FeedState, route: MethodRouter<FeedState>) -> Router {
    let api = Router::new()
        .route("/seconds", route)
        .layer(from_fn_with_state(served.clone(), held));
    Router::new()
        .nest("/api/feed/v1", api)
        .with_state(served.clone())
}

async fn the_lane_is_held(served: &FeedState, expected: bool) -> bool {
    for _ in 0..250 {
        if served.limits.hold(usize::MAX).await.is_none() == expected {
            return true;
        }
        sleep(Duration::from_millis(2)).await;
    }
    false
}

async fn a_client_of(served: &FeedState, app: Router) -> (TcpStream, JoinHandle<io::Result<()>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let bounded = StallLimit {
        listener,
        stall: STALL,
    };
    let serving = tokio::spawn(axum::serve(bounded, app).into_future());
    let mut client = TcpStream::connect(address).await.unwrap();
    let asked = format!(
        "GET /api/feed/v1/seconds?key={}&fields=ltp&{WHOLE_DAY} HTTP/1.1\r\nHost: x\r\n\r\n",
        vec!["IDX:NSE:NIFTY"; 50].join("&key=")
    );
    client.write_all(asked.as_bytes()).await.unwrap();
    assert!(the_lane_is_held(served, true).await);
    (client, serving)
}

fn impatient() -> FeedState {
    let settings = LimitSettings {
        wait: Duration::from_millis(20),
        ..TARGETS
    };
    state(Gate::Development("consumer".to_string()), settings)
}

#[tokio::test]
async fn a_reader_that_stops_reading_loses_its_connection_and_its_hold() {
    let served = impatient();
    let answer = get(|| async { Body::from(vec![0_u8; LARGER_THAN_THE_SOCKETS]) });
    let app = behind_the_hold(&served, answer);
    let (client, serving) = a_client_of(&served, app).await;
    assert!(
        the_lane_is_held(&served, false).await,
        "the lane stayed held"
    );
    drop(client);
    serving.abort();
}

#[tokio::test]
async fn a_read_is_told_to_stop_when_its_client_closes_the_socket() {
    let served = impatient();
    let reading = get(|Extension(reading): Extension<Reading>| async move {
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
    });
    let app = behind_the_hold(&served, reading);
    let (client, serving) = a_client_of(&served, app).await;
    drop(client);
    let released = timeout(Duration::from_millis(500), async {
        the_lane_is_held(&served, false).await
    });
    assert_eq!(released.await.ok(), Some(true), "the read went on");
    serving.abort();
}
