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

fn state_with(configured: bool, gate: AccessGate) -> AppState {
    AppState {
        configured,
        db: None,
        gate: Arc::new(gate),
        mcp_gate: Arc::new(crate::auth::mcp::McpGate::Closed),
        clock: Arc::new(crate::clock::SystemClock),
        session_days: 7,
        catalogues: Arc::new(crate::catalogue::Catalogues::default()),
        sources: None,
        app_data: None,
        lot_refresh_configured: false,
        span_dir: None,
        rates_dir: None,
        candles_dir: None,
        cache_dir: None,
        replays: Arc::default(),
        limits: Arc::new(limits::Limits::default()),
        stock_lists: Arc::default(),
        chain_expiries: Arc::default(),
        lot_rises: Arc::default(),
        undated_rates: Arc::default(),
        what_if: crate::replay::whatif::installed::WhatIf::absent(),
        boards: Arc::default(),
        live: Arc::new(crate::live::desk::Live::of(
            &crate::live::settings::LiveSetup::from_lookup(|_| None),
            None,
        )),
    }
}

fn state(configured: bool) -> AppState {
    state_with(
        configured,
        AccessGate::Development("dev@example.com".to_string()),
    )
}

#[tokio::test]
async fn health_says_unconfigured_and_the_version() {
    let ui = built_dashboard();
    let (status, body) = get(router(state(false), ui.path()), "/health").await;
    assert_eq!(status, StatusCode::OK);
    let body: serde_json::Value = serde_json::from_str(&body).unwrap();
    assert_eq!(
        body,
        json!({
            "status": "unconfigured",
            "version": env!("CARGO_PKG_VERSION"),
            "db": "unconfigured",
            "archive_days": null,
            "store_days": null,
        })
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
    let mut state = state(true);
    state.db = Some(pool);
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

#[tokio::test]
async fn health_needs_no_access_but_the_dashboard_and_the_api_do() {
    let ui = built_dashboard();
    let closed = || router(state_with(true, AccessGate::Closed), ui.path());
    assert_eq!(get(closed(), "/health").await.0, StatusCode::OK);
    for path in ["/", "/runs/7", "/api/v1/auth/identity", "/api/v1/nowhere"] {
        let (status, body) = get(closed(), path).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{path}");
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(&body).unwrap(),
            json!({"error": {"code": "access_required", "message": ""}}),
            "{path}"
        );
    }
}

#[tokio::test]
async fn an_unknown_api_path_is_not_found_not_the_dashboard() {
    let ui = built_dashboard();
    let (status, body) = get(router(state(true), ui.path()), "/api/v1/nowhere").await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&body).unwrap()["error"]["code"],
        "not_found"
    );
}

#[tokio::test]
async fn without_a_database_an_api_route_is_unconfigured() {
    let ui = built_dashboard();
    let (status, body) = get(router(state(true), ui.path()), "/api/v1/auth/me").await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(body.contains(r#""code":"unconfigured""#), "{body}");
}

fn signed_in() -> crate::auth::session::SignedIn {
    let now = time::OffsetDateTime::now_utc();
    let id = uuid::Uuid::now_v7();
    crate::auth::session::SignedIn {
        user: crate::db::users::UserRow {
            id,
            username: "reader".to_string(),
            role: "user".to_string(),
            password_hash: String::new(),
            must_change_password: false,
            active: true,
            storage_quota_bytes: None,
            created_at: now,
            last_login_at: None,
        },
        session: crate::db::sessions::SessionRow {
            id_hash: vec![0; 32],
            user_id: id,
            csrf_token: String::new(),
            expires_at: now + time::Duration::hours(1),
            revoked_at: None,
        },
        access_email: "reader@example.com".to_string(),
        client: crate::auth::session::Client::default(),
    }
}

async fn inner_get(request: Request<Body>) -> StatusCode {
    let mut state = state(true);
    state.db = Some(
        PgPoolOptions::new()
            .connect_lazy("postgres://u:p@127.0.0.1:1/x")
            .unwrap(),
    );
    routes()
        .with_state(state)
        .oneshot(request)
        .await
        .unwrap()
        .status()
}

#[tokio::test]
async fn the_inner_routes_answer_a_caller_already_signed_in() {
    let mut request = Request::get("/api/v1/strategies/schema")
        .body(Body::empty())
        .unwrap();
    request
        .extensions_mut()
        .insert(crate::auth::session::Authentication(Ok(signed_in())));
    assert_eq!(inner_get(request).await, StatusCode::OK);
    let bare = Request::get("/api/v1/strategies/schema")
        .body(Body::empty())
        .unwrap();
    assert_eq!(inner_get(bare).await, StatusCode::UNAUTHORIZED);
}
