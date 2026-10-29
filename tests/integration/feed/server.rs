use crate::http::get;
use ssp_feed::config::FeedConfig;
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::spawn_blocking;

#[tokio::test]
async fn run_serves_health_until_shutdown_then_returns_ok() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let config = FeedConfig::from_lookup(|_| None).unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let server = tokio::spawn(ssp_feed::run(config, listener, async move {
        stopped.await.ok();
    }));
    let (status, body) = spawn_blocking(move || get(addr, "/health")).await.unwrap();
    assert_eq!(status, 200);
    assert!(body.contains(r#""status":"unconfigured""#), "{body}");
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}
