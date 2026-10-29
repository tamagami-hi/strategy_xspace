use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};

#[derive(Debug, Clone)]
pub struct FeedState {
    pub configured: bool,
}

pub fn router(state: FeedState) -> Router {
    Router::new()
        .route("/health", get(health))
        .with_state(state)
}

async fn health(State(state): State<FeedState>) -> Json<Value> {
    let status = if state.configured {
        "ok"
    } else {
        "unconfigured"
    };
    Json(json!({ "status": status, "version": env!("CARGO_PKG_VERSION") }))
}

#[cfg(test)]
#[path = "../../../tests/unit/feed/http.rs"]
mod tests;
