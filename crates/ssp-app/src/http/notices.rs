use crate::admin::users::page_request;
use crate::auth::login::unix_ms;
use crate::auth::session::SignedIn;
use crate::db::notifications::{self, NoticeRow};
use crate::db::page::PageQuery;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct NoticeQuery {
    pub unread: Option<bool>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

fn view(row: NoticeRow) -> Value {
    json!({
        "id": row.id,
        "kind": row.kind,
        "actor": { "id": row.actor_id, "username": row.actor_username },
        "owner": { "username": row.owner_username },
        "receiver": { "username": row.receiver_username },
        "subject": { "kind": row.subject_kind, "id": row.subject_id, "name": row.subject_name },
        "created_ts": unix_ms(row.created_at),
        "read_ts": row.read_at.map(unix_ms),
    })
}

pub async fn list(
    State(state): State<AppState>,
    signed: SignedIn,
    Params(query): Params<NoticeQuery>,
) -> Result<Json<Value>, ApiError> {
    let request = page_request(&PageQuery {
        limit: query.limit,
        cursor: query.cursor,
    })?;
    let pool = state.pool()?;
    let reader = signed.user.id;
    let unread_only = query.unread.unwrap_or(false);
    let page = notifications::newest_first(pool, reader, unread_only, &request).await?;
    let unread_count = notifications::unread(pool, reader).await?;
    let page = page.map(view);
    Ok(Json(json!({
        "items": page.items,
        "next_cursor": page.next_cursor,
        "total": page.total,
        "unread_count": unread_count,
    })))
}

pub async fn read(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<StatusCode, ApiError> {
    let now = state.clock.now();
    if notifications::mark_read(state.pool()?, signed.user.id, id, now).await? {
        Ok(StatusCode::NO_CONTENT)
    } else {
        Err(ApiError::not_found())
    }
}

pub async fn read_all(
    State(state): State<AppState>,
    signed: SignedIn,
) -> Result<StatusCode, ApiError> {
    let now = state.clock.now();
    notifications::mark_all_read(state.pool()?, signed.user.id, now).await?;
    Ok(StatusCode::NO_CONTENT)
}
