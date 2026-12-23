use crate::auth::login::{actor_event, detail, unix_ms};
use crate::auth::password;
use crate::auth::rules::valid_username;
use crate::auth::session::{Admin, SignedIn};
use crate::db::audit;
use crate::db::page::{Order, Page, PageError, PageQuery, PageRequest};
use crate::db::sessions;
use crate::db::settings::quota_bytes;
use crate::db::users::{self, InsertError, NewUser, USER, UserRow};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids, Params};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Value, json};
use sqlx::PgConnection;
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct NewAccount {
    pub username: String,
}

fn present<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Value>, D::Error> {
    Value::deserialize(deserializer).map(Some)
}

#[derive(Debug, Deserialize)]
pub struct AccountChange {
    pub active: Option<bool>,
    #[serde(default, deserialize_with = "present")]
    pub storage_quota_bytes: Option<Value>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AccountView {
    pub id: Uuid,
    pub username: String,
    pub role: String,
    pub active: bool,
    pub must_change_password: bool,
    pub storage_quota_bytes: Option<i64>,
    pub created_ts: i64,
    pub last_login_ts: Option<i64>,
}

impl AccountView {
    pub fn of(user: UserRow) -> Self {
        Self {
            id: user.id,
            created_ts: unix_ms(user.created_at),
            last_login_ts: user.last_login_at.map(unix_ms),
            username: user.username,
            role: user.role,
            active: user.active,
            must_change_password: user.must_change_password,
            storage_quota_bytes: user.storage_quota_bytes,
        }
    }
}

pub fn page_refused(error: PageError) -> ApiError {
    ApiError::validation(
        error.to_string(),
        vec![detail("limit or cursor", "invalid")],
    )
}

pub fn page_request(query: &PageQuery) -> Result<PageRequest, ApiError> {
    PageRequest::parse(query).map_err(page_refused)
}

pub fn ordered_request(query: PageQuery, order: Order) -> Result<PageRequest, ApiError> {
    let cursor = order
        .untagged(query.cursor.as_deref())
        .map_err(page_refused)?;
    page_request(&PageQuery { cursor, ..query })
}

pub async fn list(
    State(state): State<AppState>,
    _: Admin,
    Params(query): Params<PageQuery>,
) -> Result<Json<Page<AccountView>>, ApiError> {
    let page = users::list(state.pool()?, &page_request(&query)?).await?;
    Ok(Json(page.map(AccountView::of)))
}

pub async fn create(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Body(account): Body<NewAccount>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let username = account.username.trim().to_lowercase();
    if !valid_username(&username) {
        let problem = detail("username", "3 to 32 of a-z, 0-9, '.', '_' and '-'");
        return Err(ApiError::validation(
            "the account is refused",
            vec![problem],
        ));
    }
    let (one_time, hash) = one_time_password().await?;
    let now = state.clock.now();
    let mut transaction = state.pool()?.begin().await?;
    let new_user = NewUser {
        username: &username,
        role: USER,
        password_hash: &hash,
        must_change_password: true,
    };
    let user = match users::insert(&mut transaction, &new_user, now).await {
        Ok(user) => user,
        Err(InsertError::Taken) => {
            return Err(ApiError::conflict("the username is taken"));
        }
        Err(InsertError::Database(error)) => return Err(error.into()),
    };
    let mut event = actor_event(
        &admin.user,
        "user_created",
        &admin.access_email,
        &admin.client,
    );
    event.target_kind = Some("user");
    event.target_id = Some(user.id.to_string());
    event.detail = Some(json!({ "username": user.username }));
    audit::record(&mut transaction, &event, now).await?;
    transaction.commit().await?;
    let body = json!({ "user": AccountView::of(user), "one_time_password": one_time });
    Ok((StatusCode::CREATED, Json(body)))
}

async fn one_time_password() -> Result<(String, String), ApiError> {
    let one_time = password::one_time();
    let secret = one_time.clone();
    let hash = tokio::task::spawn_blocking(move || password::hash(&secret))
        .await
        .map_err(ApiError::internal)?;
    Ok((one_time, hash))
}

fn console_only() -> ApiError {
    ApiError::conflict(
        "the admin's own account changes only on the VPS: ssp-app admin reset-password",
    )
}

async fn other_account(state: &AppState, id: Uuid) -> Result<UserRow, ApiError> {
    let user = users::by_id(state.pool()?, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if user.is_admin() {
        return Err(console_only());
    }
    Ok(user)
}

async fn record(
    connection: &mut PgConnection,
    admin: &SignedIn,
    action: &str,
    user: Uuid,
    change: Option<Value>,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    let mut event = actor_event(&admin.user, action, &admin.access_email, &admin.client);
    event.target_kind = Some("user");
    event.target_id = Some(user.to_string());
    event.detail = change;
    audit::record(connection, &event, now).await
}

async fn reread(state: &AppState, id: Uuid) -> Result<AccountView, ApiError> {
    let user = users::by_id(state.pool()?, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    Ok(AccountView::of(user))
}

fn asked_quota(value: &Value) -> Result<Option<i64>, ApiError> {
    quota_bytes(value).ok_or_else(|| {
        let problem = detail(
            "storage_quota_bytes",
            "null for the default, or a whole byte count from 0 through int64",
        );
        ApiError::validation("the change is refused", vec![problem])
    })
}

pub async fn change(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<Uuid>,
    Body(change): Body<AccountChange>,
) -> Result<Json<AccountView>, ApiError> {
    let quota = change
        .storage_quota_bytes
        .as_ref()
        .map(asked_quota)
        .transpose()?;
    if change.active.is_none() && quota.is_none() {
        let problem = detail("active", "send active or storage_quota_bytes");
        return Err(ApiError::validation("the change is refused", vec![problem]));
    }
    let user = other_account(&state, id).await?;
    let now = state.clock.now();
    let mut transaction = state.pool()?.begin().await?;
    if let Some(active) = change.active.filter(|active| *active != user.active) {
        users::set_active(&mut transaction, id, active, now).await?;
        if !active {
            sessions::revoke_all_but(&mut transaction, id, None, now).await?;
        }
        let action = if active {
            "user_enabled"
        } else {
            "user_disabled"
        };
        record(&mut transaction, &admin, action, id, None, now).await?;
    }
    if let Some(quota) = quota.filter(|quota| *quota != user.storage_quota_bytes) {
        users::set_quota(&mut transaction, id, quota, now).await?;
        let moved = json!({ "storage_quota_bytes": quota, "was": user.storage_quota_bytes });
        record(
            &mut transaction,
            &admin,
            "user_quota_changed",
            id,
            Some(moved),
            now,
        )
        .await?;
    }
    transaction.commit().await?;
    Ok(Json(reread(&state, id).await?))
}

pub async fn reset_password(
    State(state): State<AppState>,
    Admin(admin): Admin,
    Ids(id): Ids<Uuid>,
) -> Result<Json<Value>, ApiError> {
    other_account(&state, id).await?;
    let (one_time, hash) = one_time_password().await?;
    let now = state.clock.now();
    let mut transaction = state.pool()?.begin().await?;
    users::set_password(&mut transaction, id, &hash, true, now).await?;
    sessions::revoke_all_but(&mut transaction, id, None, now).await?;
    record(
        &mut transaction,
        &admin,
        "user_password_reset",
        id,
        None,
        now,
    )
    .await?;
    transaction.commit().await?;
    let user = reread(&state, id).await?;
    Ok(Json(json!({ "user": user, "one_time_password": one_time })))
}
