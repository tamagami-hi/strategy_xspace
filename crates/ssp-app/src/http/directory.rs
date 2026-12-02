use crate::auth::session::SignedIn;
use crate::db::users;
use crate::http::AppState;
use crate::http::error::ApiError;
use axum::Json;
use axum::extract::State;
use serde_json::{Value, json};

pub async fn list(
    State(state): State<AppState>,
    signed: SignedIn,
) -> Result<Json<Value>, ApiError> {
    let rows = users::directory(state.pool()?, signed.user.id).await?;
    let items: Vec<Value> = rows
        .into_iter()
        .map(|(id, username)| json!({ "id": id, "username": username }))
        .collect();
    Ok(Json(json!({ "items": items })))
}
