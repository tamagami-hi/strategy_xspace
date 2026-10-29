use axum::extract::State;
use axum::routing::get;
use axum::{Json, Router};
use serde_json::{Value, json};
use sqlx::PgPool;
use std::path::Path;
use std::time::Duration;
use tower_http::services::{ServeDir, ServeFile};

const DB_CHECK_TIMEOUT: Duration = Duration::from_secs(2);

#[derive(Debug, Clone)]
pub struct AppState {
    pub configured: bool,
    pub db: Option<PgPool>,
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
    let db = match &state.db {
        None => "unconfigured",
        Some(pool) => {
            let check = sqlx::query("select 1").execute(pool);
            match tokio::time::timeout(DB_CHECK_TIMEOUT, check).await {
                Ok(Ok(_)) => "ok",
                Ok(Err(_)) | Err(_) => "unreachable",
            }
        }
    };
    Json(json!({ "status": status, "version": env!("CARGO_PKG_VERSION"), "db": db }))
}

#[cfg(test)]
#[path = "../../../tests/unit/app/http.rs"]
mod tests;
