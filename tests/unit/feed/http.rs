use super::*;
use axum::body::{Body, to_bytes};
use axum::http::{Request, StatusCode};
use serde_json::json;
use tower::ServiceExt;

async fn health(configured: bool) -> (StatusCode, serde_json::Value) {
    let request = Request::get("/health").body(Body::empty()).unwrap();
    let response = router(FeedState { configured })
        .oneshot(request)
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn health_says_unconfigured_and_the_version() {
    let (status, body) = health(false).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body,
        json!({"status": "unconfigured", "version": env!("CARGO_PKG_VERSION")})
    );
}

#[tokio::test]
async fn health_says_ok_once_configured() {
    let (status, body) = health(true).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(body["status"], "ok");
}
