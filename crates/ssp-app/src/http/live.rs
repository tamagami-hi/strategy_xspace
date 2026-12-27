use crate::auth::session::SignedIn;
use crate::db::users::ADMIN;
use crate::http::AppState;
use crate::live::desk::Reader;
use axum::Json;
use axum::extract::State;
use serde_json::Value;

pub async fn status(State(state): State<AppState>, signed_in: SignedIn) -> Json<Value> {
    let reader = match signed_in.user.role == ADMIN {
        true => Reader::Admin,
        false => Reader::Others,
    };
    Json(state.live.view(reader, state.clock.now()))
}
