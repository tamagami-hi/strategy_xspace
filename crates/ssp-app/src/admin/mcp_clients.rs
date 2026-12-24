use crate::auth::login::{actor_event, detail, unix_ms};
use crate::auth::session::{Admin, SignedIn};
use crate::db::audit;
use crate::db::key_page::KeyPage;
use crate::db::mcp_clients::{self, McpClientItem, McpClientRow, NewClient};
use crate::db::page::{Page, PageQuery};
use crate::db::{settings, users};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids, Params};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;

const KIND: &str = "mcp_client";
const MOST_NAME: usize = 60;
pub const MOST_CLIENT_ID: usize = 200;
const SECRET: &str = "this is the token's secret; paste its Client ID";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NewFields {
    pub name: String,
    pub user_id: Uuid,
    pub client_id: String,
}

fn person(id: Uuid, username: &str) -> Value {
    json!({"id": id, "username": username})
}

pub fn view(item: &McpClientItem) -> Value {
    json!({
        "id": item.id,
        "name": item.name,
        "user": person(item.user_id, &item.username),
        "client_id": item.client_id,
        "created_ts": unix_ms(item.created_at),
        "created_by": person(item.created_by, &item.created_by_username),
        "last_used_ts": item.last_used_at.map(unix_ms),
        "last_address": item.last_address,
        "calls_24h": item.calls_24h,
        "revoked_ts": item.revoked_at.map(unix_ms),
        "last_refused": item.refused_at.map(|at| json!({
            "ts": unix_ms(at),
            "reason": item.refused_reason,
        })),
    })
}

pub fn looks_secret(text: &str) -> bool {
    text.starts_with("cfast_")
        || (text.len() == 64 && text.bytes().all(|byte| byte.is_ascii_hexdigit()))
}

fn checked(fields: &NewFields) -> Result<(String, String), ApiError> {
    let mut problems = Vec::new();
    let name = fields.name.trim().to_string();
    if !(1..=MOST_NAME).contains(&name.chars().count()) {
        problems.push(detail("name", "1 to 60 characters"));
    }
    let client_id = fields.client_id.trim().to_string();
    if looks_secret(&client_id) {
        problems.push(detail("client_id", SECRET));
    } else if client_id.is_empty()
        || client_id.chars().any(char::is_whitespace)
        || client_id.len() > MOST_CLIENT_ID
    {
        problems.push(detail(
            "client_id",
            "a service token's Client ID: no spaces, at most 200 characters",
        ));
    }
    if problems.is_empty() {
        Ok((name, client_id))
    } else {
        Err(ApiError::validation("the connection is refused", problems))
    }
}

async fn record(
    connection: &mut PgConnection,
    state: &AppState,
    admin: &SignedIn,
    action: &str,
    row: &McpClientRow,
    username: &str,
) -> sqlx::Result<()> {
    let mut event = actor_event(&admin.user, action, &admin.access_email, &admin.client);
    event.target_kind = Some(KIND);
    event.target_id = Some(row.id.to_string());
    event.detail = Some(json!({
        "name": row.name,
        "user": person(row.user_id, username),
        "client_id": row.client_id,
    }));
    audit::record(connection, &event, state.clock.now()).await
}

fn taken(error: sqlx::Error) -> ApiError {
    match &error {
        sqlx::Error::Database(found) if found.is_unique_violation() => {
            ApiError::conflict("a live connection has that name or that Client ID")
        }
        _ => error.into(),
    }
}

pub async fn list(
    State(state): State<AppState>,
    _: Admin,
    Params(query): Params<PageQuery>,
) -> Result<Json<Value>, ApiError> {
    let pool = state.pool()?;
    let page = KeyPage::parse(&query, "mcp_clients", mcp_clients::valid_key)
        .map_err(|error| ApiError::bad_request(error.to_string()))?;
    let found: Page<Value> = mcp_clients::list(pool, &page, state.clock.now())
        .await?
        .map(|item| view(&item));
    Ok(Json(json!({
        "configured": state.mcp_gate.configured(),
        "enabled": settings::mcp_enabled(pool).await?,
        "most": settings::mcp_max_clients(pool).await?,
        "active": mcp_clients::active_count(pool).await?,
        "items": found.items,
        "next_cursor": found.next_cursor,
        "total": found.total,
    })))
}

pub async fn add(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(fields): Body<NewFields>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let (name, client_id) = checked(&fields)?;
    let pool = state.pool()?;
    let user = users::by_id(pool, fields.user_id)
        .await?
        .filter(|user| user.active)
        .ok_or_else(ApiError::not_found)?;
    let mut transaction = pool.begin().await?;
    settings::lock(&mut transaction).await?;
    let live: i64 = sqlx::query_scalar(
        "select count(*) from mcp_clients where revoked_at is null \
         and (name = $1 or client_id = $2)",
    )
    .bind(&name)
    .bind(&client_id)
    .fetch_one(&mut *transaction)
    .await?;
    if live > 0 {
        return Err(ApiError::conflict(
            "a live connection has that name or that Client ID",
        ));
    }
    if let Some(most) = settings::mcp_max_clients(&mut *transaction).await?
        && mcp_clients::active_count(&mut *transaction).await? >= most
    {
        return Err(ApiError::limit_reached(format!(
            "{most} connections are live, the most allowed; revoke one or raise the limit"
        )));
    }
    let now = state.clock.now();
    let new = NewClient {
        name: &name,
        user_id: user.id,
        client_id: &client_id,
        created_by: admin.user.id,
    };
    let row = mcp_clients::insert(&mut transaction, &new, now)
        .await
        .map_err(taken)?;
    record(
        &mut transaction,
        &state,
        &admin,
        "mcp_client_added",
        &row,
        &user.username,
    )
    .await?;
    transaction.commit().await?;
    let item = McpClientItem {
        id: row.id,
        name: row.name,
        user_id: user.id,
        username: user.username,
        client_id: row.client_id,
        created_at: row.created_at,
        created_by: admin.user.id,
        created_by_username: admin.user.username.clone(),
        last_used_at: None,
        last_address: None,
        calls_24h: 0,
        revoked_at: None,
        refused_at: None,
        refused_reason: None,
    };
    Ok((StatusCode::CREATED, Json(view(&item))))
}

pub async fn revoke(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<Uuid>,
) -> Result<StatusCode, ApiError> {
    let pool = state.pool()?;
    let mut transaction = pool.begin().await?;
    let row = mcp_clients::by_id(&mut *transaction, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if mcp_clients::revoke(&mut transaction, id, admin.user.id, state.clock.now()).await? {
        let username = users::by_id(pool, row.user_id)
            .await?
            .map(|user| user.username)
            .unwrap_or_default();
        record(
            &mut transaction,
            &state,
            &admin,
            "mcp_client_revoked",
            &row,
            &username,
        )
        .await?;
    }
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}
