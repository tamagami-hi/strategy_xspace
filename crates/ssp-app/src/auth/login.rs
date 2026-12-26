use crate::admin::rate_check::in_force_at;
use crate::admin::to_do;
use crate::auth::cookie;
use crate::auth::gate::AccessEmail;
use crate::auth::password::{self, PasswordProblem};
use crate::auth::session::{Changing, Client};
use crate::auth::token::{random_token, sha256};
use crate::db::attempts;
use crate::db::audit::{self, AuditEvent};
use crate::db::jobs;
use crate::db::notifications;
use crate::db::rate_rows;
use crate::db::sessions::{self, NewSession};
use crate::db::users::{self, UserRow};
use crate::http::AppState;
use crate::http::error::{ApiError, Detail};
use crate::http::extract::Body;
use crate::jobs::queue::Kind;
use crate::jobs::rate_import;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::http::header::SET_COOKIE;
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::PgPool;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

pub const RATE_STALE_AFTER: Duration = Duration::days(8);

#[derive(Debug, Deserialize)]
pub struct Credentials {
    pub username: String,
    pub password: String,
}

#[derive(Debug, Deserialize)]
pub struct PasswordChange {
    pub current_password: String,
    pub new_password: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UserView {
    pub id: Uuid,
    pub username: String,
    pub role: String,
    pub must_change_password: bool,
}

impl UserView {
    pub fn of(user: &UserRow) -> Self {
        Self {
            id: user.id,
            username: user.username.clone(),
            role: user.role.clone(),
            must_change_password: user.must_change_password,
        }
    }
}

pub fn accepts(
    candidate: Option<&UserRow>,
    password: &str,
    verify: impl FnOnce(&str, &str) -> bool,
) -> bool {
    let hash: &str = match candidate {
        Some(user) => &user.password_hash,
        None => password::dummy_hash(),
    };
    let matches = verify(password, hash);
    candidate.is_some_and(|user| matches && user.active)
}

pub async fn identity(AccessEmail(email): AccessEmail) -> Json<Value> {
    Json(json!({ "access_email": email }))
}

pub async fn login(
    State(state): State<AppState>,
    AccessEmail(access_email): AccessEmail,
    client: Client,
    Body(credentials): Body<Credentials>,
) -> Result<Response, ApiError> {
    let pool = state.pool()?.clone();
    let now = state.clock.now();
    let username = credentials.username.trim().to_lowercase();
    let address = client.address.as_deref();
    let locked = attempts::locked(&pool, &username, address, now).await?;
    let found = users::by_username(&pool, &username).await?;
    let candidate = found.filter(|_| !locked);
    let (accepted, candidate, rehashed) = tokio::task::spawn_blocking(move || {
        let accepted = accepts(candidate.as_ref(), &credentials.password, password::verify);
        let rehashed = candidate
            .as_ref()
            .filter(|user| accepted && password::needs_rehash(&user.password_hash))
            .map(|_| password::hash(&credentials.password));
        (accepted, candidate, rehashed)
    })
    .await
    .map_err(ApiError::internal)?;
    attempts::record(&pool, &username, address, accepted, now).await?;
    let mut event = AuditEvent {
        actor_username: Some(&username),
        access_email: Some(&access_email),
        address,
        ..AuditEvent::default()
    };
    let Some(user) = candidate.filter(|_| accepted) else {
        event.action = "sign_in_failed";
        audit::record(&mut *pool.acquire().await?, &event, now).await?;
        return Err(ApiError::invalid_credentials());
    };
    users::signed_in(&pool, user.id, now).await?;
    if let Some(rehashed) = rehashed {
        let mut connection = pool.acquire().await?;
        let must_change = user.must_change_password;
        users::set_password(&mut connection, user.id, &rehashed, must_change, now).await?;
    }
    let csrf_token = random_token();
    let cookie_value = random_token();
    let expires_at = now + Duration::days(state.session_days);
    sessions::create(
        &pool,
        &NewSession {
            id_hash: &sha256(&cookie_value),
            user_id: user.id,
            csrf_token: &csrf_token,
            access_email: &access_email,
            created_at: now,
            expires_at,
            user_agent: client.user_agent.as_deref(),
            address: client.address.clone(),
        },
    )
    .await?;
    event.action = "sign_in";
    event.actor_id = Some(user.id);
    audit::record(&mut *pool.acquire().await?, &event, now).await?;
    let body = json!({ "user": UserView::of(&user), "csrf_token": csrf_token });
    let set_cookie = cookie::set_session(&cookie_value, (expires_at - now).whole_seconds());
    Ok(([(SET_COOKIE, set_cookie)], Json(body)).into_response())
}

pub async fn logout(
    State(state): State<AppState>,
    Changing(signed): Changing,
) -> Result<Response, ApiError> {
    let pool = state.pool()?;
    let now = state.clock.now();
    sessions::revoke(pool, &signed.session.id_hash, now).await?;
    let event = actor_event(
        &signed.user,
        "sign_out",
        &signed.access_email,
        &signed.client,
    );
    audit::record(&mut *pool.acquire().await?, &event, now).await?;
    let clear = [(SET_COOKIE, cookie::clear_session())];
    Ok((StatusCode::NO_CONTENT, clear).into_response())
}

pub async fn me(
    State(state): State<AppState>,
    Changing(signed): Changing,
) -> Result<Json<Value>, ApiError> {
    let pool = state.pool()?;
    let (reminders, to_do) = if signed.user.is_admin() {
        let mut reminders = rate_reminder(pool, state.clock.now()).await?;
        reminders.extend(lot_refresh_reminder(pool).await?);
        reminders.extend(rate_import_reminder(pool).await?);
        (reminders, to_do::to_do(&state).await?)
    } else {
        (Vec::new(), Vec::new())
    };
    let unread = notifications::unread(pool, signed.user.id).await?;
    Ok(Json(json!({
        "user": UserView::of(&signed.user),
        "csrf_token": signed.session.csrf_token,
        "access_email": signed.access_email,
        "session_expires_ts": unix_ms(signed.session.expires_at),
        "reminders": reminders,
        "to_do": to_do,
        "unread_notifications": unread,
    })))
}

async fn lot_refresh_reminder(pool: &PgPool) -> sqlx::Result<Option<Value>> {
    let last = jobs::last_ended(pool, Kind::LotRefresh).await?;
    Ok(last.filter(|last| last.status == "failed").map(|last| {
        json!({
            "kind": "lot_refresh_failed",
            "failed_ts": unix_ms(last.finished_at),
            "error": last.error,
        })
    }))
}

async fn rate_reminder(pool: &PgPool, now: OffsetDateTime) -> sqlx::Result<Vec<Value>> {
    let entered = rate_rows::newest_admin_entry(pool).await?;
    let fetched = rate_import::newest_fetch_read(pool).await?;
    let recent = |at: Option<OffsetDateTime>| at.is_some_and(|at| now - at <= RATE_STALE_AFTER);
    if recent(entered) || recent(fetched) {
        return Ok(Vec::new());
    }
    let mut connection = pool.acquire().await?;
    let rows = rate_rows::table(&mut connection).await?;
    Ok(vec![json!({
        "kind": "risk_free_rate_stale",
        "last_entered_ts": entered.map(unix_ms),
        "last_fetched_ts": fetched.map(unix_ms),
        "in_force": in_force_at(&rows, now),
    })])
}

async fn rate_import_reminder(pool: &PgPool) -> sqlx::Result<Option<Value>> {
    let last = jobs::last_ended(pool, Kind::RateImport).await?;
    Ok(last.filter(|last| last.status == "failed").map(|last| {
        json!({
            "kind": "rate_import_failed",
            "failed_ts": unix_ms(last.finished_at),
            "error": last.error,
        })
    }))
}

pub async fn change_password(
    State(state): State<AppState>,
    Changing(signed): Changing,
    Body(change): Body<PasswordChange>,
) -> Result<StatusCode, ApiError> {
    let pool = state.pool()?;
    let user = signed.user.clone();
    password::check_rule(&change.new_password, &user.username)
        .map_err(|problem| refused("new_password", problem))?;
    let new_hash = tokio::task::spawn_blocking(move || {
        password::verify(&change.current_password, &user.password_hash)
            .then(|| password::hash(&change.new_password))
    })
    .await
    .map_err(ApiError::internal)?
    .ok_or_else(|| {
        let detail = detail("current_password", "does not match");
        ApiError::validation("the current password does not match", vec![detail])
    })?;
    let now = state.clock.now();
    let mut transaction = pool.begin().await?;
    users::set_password(&mut transaction, signed.user.id, &new_hash, false, now).await?;
    let keep = signed.session.id_hash.as_slice();
    sessions::revoke_all_but(&mut transaction, signed.user.id, Some(keep), now).await?;
    let event = actor_event(
        &signed.user,
        "password_change",
        &signed.access_email,
        &signed.client,
    );
    audit::record(&mut transaction, &event, now).await?;
    transaction.commit().await?;
    Ok(StatusCode::NO_CONTENT)
}

pub fn actor_event<'a>(
    user: &'a UserRow,
    action: &'a str,
    access_email: &'a str,
    client: &'a Client,
) -> AuditEvent<'a> {
    AuditEvent {
        actor_id: Some(user.id),
        actor_username: Some(&user.username),
        action,
        access_email: Some(access_email),
        address: client.address.as_deref(),
        ..AuditEvent::default()
    }
}

pub fn refused(path: &str, problem: PasswordProblem) -> ApiError {
    ApiError::validation(
        problem.to_string(),
        vec![detail(path, &problem.to_string())],
    )
}

pub fn detail(path: &str, problem: &str) -> Detail {
    Detail {
        path: path.to_string(),
        problem: problem.to_string(),
    }
}

pub fn unix_ms(at: OffsetDateTime) -> i64 {
    (at.unix_timestamp_nanos() / 1_000_000) as i64
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/auth/login.rs"]
mod tests;
