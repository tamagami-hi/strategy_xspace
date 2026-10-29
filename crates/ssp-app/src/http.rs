use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};
use std::path::Path;
use tower_http::services::{ServeDir, ServeFile};

#[derive(Debug, Clone)]
pub struct AppState {
    pub configured: bool,
}

pub fn router(state: AppState, ui_dir: &Path) -> Router {
    let dashboard = ServeDir::new(ui_dir).fallback(ServeFile::new(ui_dir.join("index.html")));
    Router::new()
        .route("/health", get(health))
        .fallback_service(dashboard)
        .with_state(state)
}

async fn health(State(state): State<AppState>) -> Json<Value> {
    let status = if state.configured {
        "ok"
    } else {
        "unconfigured"
    };
    Json(json!({ "status": status, "version": env!("CARGO_PKG_VERSION") }))
}

#[cfg(test)]
#[path = "../../../tests/unit/app/http.rs"]
mod tests;
