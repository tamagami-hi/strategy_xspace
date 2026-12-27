use crate::auth::session::SignedIn;
use crate::http::AppState;
use axum::Json;
use axum::extract::State;
use serde_json::Value;

pub async fn status(State(state): State<AppState>, _: SignedIn) -> Json<Value> {
    Json(state.live.view(state.clock.now()))
}
