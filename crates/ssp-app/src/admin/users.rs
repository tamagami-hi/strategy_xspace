use crate::auth::login::{actor_event, detail, unix_ms};
use crate::auth::password;
use crate::auth::rules::{valid_email, valid_username};
use crate::auth::session::Admin;
use crate::db::audit;
use crate::db::page::{Page, PageQuery, PageRequest};
use crate::db::users::{self, InsertError, NewUser, USER, UserRow};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Params};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct NewAccount {
    pub username: String,
    pub email: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AccountView {
    pub id: Uuid,
    pub username: String,
    pub email: String,
    pub role: String,
    pub active: bool,
    pub must_change_password: bool,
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
            email: user.email,
            role: user.role,
            active: user.active,
            must_change_password: user.must_change_password,
        }
    }
}

pub fn page_request(query: &PageQuery) -> Result<PageRequest, ApiError> {
    PageRequest::parse(query).map_err(|error| {
        ApiError::validation(
            error.to_string(),
            vec![detail("limit or cursor", "invalid")],
        )
    })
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
    let email = account.email.trim().to_lowercase();
    let mut problems = Vec::new();
    if !valid_username(&username) {
        problems.push(detail("username", "3 to 32 of a-z, 0-9, '.', '_' and '-'"));
    }
    if !valid_email(&email) {
        problems.push(detail("email", "not an email address"));
    }
    if !problems.is_empty() {
        return Err(ApiError::validation("the account is refused", problems));
    }
    let one_time = password::one_time();
    let secret = one_time.clone();
    let hash = tokio::task::spawn_blocking(move || password::hash(&secret))
        .await
        .map_err(ApiError::internal)?;
    let now = state.clock.now();
    let mut transaction = state.pool()?.begin().await?;
    let new_user = NewUser {
        username: &username,
        email: &email,
        role: USER,
        password_hash: &hash,
        must_change_password: true,
    };
    let user = match users::insert(&mut transaction, &new_user, now).await {
        Ok(user) => user,
        Err(InsertError::Taken) => {
            return Err(ApiError::conflict("the username or the email is taken"));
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
