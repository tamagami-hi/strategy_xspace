use crate::admin::users::ordered_request;
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::SignedIn;
use crate::db::caller::Caller;
use crate::db::page::{Order, Page, PageQuery};
use crate::db::shares::{self, ShareError, ShareRow, Shared, SharedRun};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids, Params};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct NewShare {
    pub grantee_username: String,
}

#[derive(Debug, Serialize)]
pub struct SharedRunView {
    pub run_id: Uuid,
    pub name: String,
    pub owner: Value,
    pub strategy_name: String,
    pub shared_ts: i64,
    pub metrics: Value,
}

#[derive(Debug, Default, Deserialize)]
pub struct SharedQuery {
    pub order: Option<Order>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

fn share_view(row: &ShareRow) -> Value {
    json!({
        "grantee": { "id": row.grantee_id, "username": row.grantee_username },
        "created_ts": unix_ms(row.created_at),
    })
}

fn shared_view(row: SharedRun) -> SharedRunView {
    SharedRunView {
        run_id: row.run_id,
        name: row.name,
        owner: json!({ "username": row.owner_username }),
        strategy_name: row.strategy_name,
        shared_ts: unix_ms(row.shared_at),
        metrics: row.metrics.map_or(Value::Null, |metrics| metrics.0),
    }
}

pub async fn create(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(run_id): Ids<Uuid>,
    Body(share): Body<NewShare>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let caller = Caller::of(&signed);
    let now = state.clock.now();
    match shares::share(state.pool()?, &caller, run_id, &share.grantee_username, now).await {
        Ok(Shared::Created(row)) => Ok((StatusCode::CREATED, Json(share_view(&row)))),
        Ok(Shared::Existing(row)) => Ok((StatusCode::OK, Json(share_view(&row)))),
        Err(ShareError::NotFound | ShareError::NoSuchUser) => Err(ApiError::not_found()),
        Err(ShareError::Own) => Err(ApiError::validation(
            "a run is its owner's already",
            vec![detail("grantee_username", "the run's owner")],
        )),
        Err(ShareError::Database(error)) => Err(error.into()),
    }
}

pub async fn list(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(run_id): Ids<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let caller = Caller::of(&signed);
    let rows = shares::list(state.pool()?, &caller, run_id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let items: Vec<Value> = rows.iter().map(share_view).collect();
    Ok(Json(json!({ "items": items })))
}

pub async fn withdraw(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids((run_id, grantee_id)): Ids<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    let caller = Caller::of(&signed);
    let now = state.clock.now();
    if shares::withdraw(state.pool()?, &caller, run_id, grantee_id, now).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::not_found())
    }
}

pub async fn shared_with_me(
    State(state): State<AppState>,
    signed: SignedIn,
    Params(query): Params<SharedQuery>,
) -> Result<Json<Page<SharedRunView>>, ApiError> {
    let caller = Caller::of(&signed);
    let order = query.order.unwrap_or_default();
    let page = PageQuery {
        limit: query.limit,
        cursor: query.cursor,
    };
    let request = ordered_request(page, order)?;
    let page = shares::shared_with(state.pool()?, &caller, order, &request).await?;
    Ok(Json(page.map(shared_view)))
}
