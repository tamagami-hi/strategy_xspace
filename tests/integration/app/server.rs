use crate::db::TestDatabase;
use crate::http::get;
use ssp_app::config::AppConfig;
use std::net::SocketAddr;
use std::time::{Duration, Instant};
use tokio::net::TcpListener;
use tokio::sync::oneshot;
use tokio::task::{JoinHandle, spawn_blocking};

struct Running {
    addr: SocketAddr,
    stop: oneshot::Sender<()>,
    server: JoinHandle<anyhow::Result<()>>,
}

async fn start(config: AppConfig) -> Running {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let (stop, stopped) = oneshot::channel::<()>();
    let server = tokio::spawn(ssp_app::run(config, listener, async move {
        stopped.await.ok();
    }));
    Running { addr, stop, server }
}

async fn health(addr: SocketAddr) -> (u16, String) {
    spawn_blocking(move || get(addr, "/health")).await.unwrap()
}

impl Running {
    async fn stop(self) {
        self.stop.send(()).unwrap();
        self.server.await.unwrap().unwrap();
    }
}

#[tokio::test]
async fn run_serves_health_until_shutdown_then_returns_ok() {
    let running = start(AppConfig::from_lookup(|_| None).unwrap()).await;
    let (status, body) = health(running.addr).await;
    assert_eq!(status, 200);
    assert!(body.contains(r#""status":"unconfigured""#), "{body}");
    assert!(body.contains(r#""db":"unconfigured""#), "{body}");
    running.stop().await;
}

#[tokio::test]
async fn configured_on_a_fresh_database_it_migrates_and_answers_ok() {
    let database = TestDatabase::empty().await;
    let url = database.url.clone();
    let config = AppConfig::from_lookup(|name| match name {
        "SSP_DATABASE_URL" => Some(url.clone()),
        "SSP_ARCHIVE_DIR" => Some("/data/archive".to_string()),
        "SSP_APP_DATA_DIR" => Some("/app/data".to_string()),
        "SSP_REQUIRE_ACCESS" => Some("false".to_string()),
        "SSP_HTTP_ADDR" => Some("127.0.0.1:47450".to_string()),
        "SSP_ADMIN_USERNAME" => Some("admin".to_string()),
        "SSP_ADMIN_PASSWORD" => Some("the admin's password".to_string()),
        "SSP_ADMIN_EMAIL" => Some("admin@example.com".to_string()),
        _ => None,
    })
    .unwrap();
    let running = start(config).await;
    let (status, body) = health(running.addr).await;
    assert_eq!(status, 200);
    assert!(body.contains(r#""status":"ok""#), "{body}");
    assert!(body.contains(r#""db":"ok""#), "{body}");
    running.stop().await;
    database.drop(None).await;
}

#[tokio::test]
async fn a_malformed_database_url_stops_run_at_once() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let config = AppConfig::from_lookup(|name| {
        (name == "SSP_DATABASE_URL").then(|| "not a database url".to_string())
    })
    .unwrap();
    let started = Instant::now();
    let result = ssp_app::run(config, listener, std::future::pending()).await;
    assert!(result.is_err());
    assert!(started.elapsed() < Duration::from_secs(2));
}
