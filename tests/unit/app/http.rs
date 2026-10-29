use super::*;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use std::fs;
use std::time::{Duration, Instant};
use tower::ServiceExt;

const INDEX: &str = "<!doctype html><title>StrategySpace</title>";

async fn get(app: Router, path: &str) -> (StatusCode, String) {
    let request = Request::get(path).body(Body::empty()).unwrap();
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, String::from_utf8(bytes.to_vec()).unwrap())
}

fn built_dashboard() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("index.html"), INDEX).unwrap();
    fs::create_dir(dir.path().join("assets")).unwrap();
    fs::write(dir.path().join("assets").join("a.js"), "export {};").unwrap();
    dir
}

fn state(configured: bool) -> AppState {
    AppState {
        configured,
        db: None,
    }
}

#[tokio::test]
async fn health_says_unconfigured_and_the_version() {
    let ui = built_dashboard();
    let (status, body) = get(router(state(false), ui.path()), "/health").await;
    assert_eq!(status, StatusCode::OK);
    let body: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        body,
        json!({"status": "unconfigured", "version": env!("CARGO_PKG_VERSION"), "db": "unconfigured"})
    );
}

#[tokio::test]
async fn health_says_ok_once_configured() {
    let ui = built_dashboard();
    let (_, body) = get(router(state(true), ui.path()), "/health").await;
    let body: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["status"], "ok");
}

#[tokio::test]
async fn health_says_the_database_is_unreachable_within_three_seconds() {
    let ui = built_dashboard();
    let pool = PgPoolOptions::new()
        .connect_lazy("postgres://u:p@127.0.0.1:1/x")
        .unwrap();
    let state = AppState {
        configured: true,
        db: Some(pool),
    };
    let started = Instant::now();
    let (status, body) = get(router(state, ui.path()), "/health").await;
    assert!(started.elapsed() < Duration::from_secs(3));
    assert_eq!(status, StatusCode::OK);
    let body: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(body["db"], "unreachable");
}

#[tokio::test]
async fn the_root_serves_the_dashboard_index() {
    let ui = built_dashboard();
    let (status, body) = get(router(state(false), ui.path()), "/").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, INDEX);
}

#[tokio::test]
async fn an_asset_is_served_as_its_file() {
    let ui = built_dashboard();
    let (status, body) = get(router(state(false), ui.path()), "/assets/a.js").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, "export {};");
}

#[tokio::test]
async fn a_client_route_falls_back_to_the_index() {
    let ui = built_dashboard();
    let (status, body) = get(router(state(false), ui.path()), "/runs/7").await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body, INDEX);
}

#[tokio::test]
async fn without_a_built_dashboard_the_root_is_not_found() {
    let ui = tempfile::tempdir().unwrap();
    let (status, _) = get(router(state(false), ui.path()), "/").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
}
