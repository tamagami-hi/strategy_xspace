use crate::admin::users::page_request;
use crate::auth::session::Admin;
use crate::db::caller::Caller;
use crate::db::page::{Page, PageQuery};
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
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

pub async fn list(
    State(state): State<AppState>,
    _: Admin,
    Params(query): Params<SharesQuery>,
) -> Result<Json<Page<Value>>, ApiError> {
    let request = page_request(&PageQuery {
        limit: query.limit,
        cursor: query.cursor,
    })?;
    let page = share_lists::involving(state.pool()?, query.user, &request).await?;
    Ok(listed(page))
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
