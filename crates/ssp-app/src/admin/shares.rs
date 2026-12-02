use crate::auth::session::Admin;
use crate::db::caller::Caller;
use crate::db::{share_lists, shares};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::http::given::listed;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct SharesQuery {
    pub user: Option<Uuid>,
}

pub async fn list(
    State(state): State<AppState>,
    _: Admin,
    Params(query): Params<SharesQuery>,
) -> Result<Json<Value>, ApiError> {
    let rows = share_lists::involving(state.pool()?, query.user).await?;
    Ok(listed(rows))
}

pub async fn stop(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids((run_id, grantee_id)): Ids<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let caller = Caller::of(&admin);
    let now = state.clock.now();
    if shares::stop_any(state.pool()?, &caller, run_id, grantee_id, now).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::not_found())
    }
}
