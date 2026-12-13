use crate::http::AppState;
use crate::jobs::transcode;
use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::time::Duration;

const DB_CHECK_TIMEOUT: Duration = Duration::from_secs(2);

async fn store_days(cache: Option<PathBuf>) -> Option<usize> {
    let cache = cache?;
    let days = tokio::task::spawn_blocking(move || transcode::days_of(&cache)).await;
    days.ok()?.ok().map(|days| days.len())
}

pub async fn health(State(state): State<AppState>) -> Json<Value> {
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
    Json(json!({
        "status": status,
        "version": env!("CARGO_PKG_VERSION"),
        "db": db,
        "archive_days": state.catalogues.archive_days(),
        "store_days": store_days(state.cache_dir.clone()).await,
    }))
}
