use crate::auth::login::actor_event;
use crate::auth::session::SignedIn;
use crate::db::admin_rows::RowError;
use crate::db::audit;
use crate::db::cost_rows::{self, CostTable};
use crate::http::AppState;
use crate::http::error::ApiError;
use serde_json::{Value, json};
use sqlx::PgConnection;

pub fn source_of(admin: &SignedIn) -> String {
    format!("entered by {}", admin.user.username)
}

pub fn conflict(error: RowError, key: impl FnOnce() -> String) -> ApiError {
    match error {
        RowError::Taken => ApiError::conflict(format!("a row for {} exists", key())),
        RowError::Database(error) => error.into(),
    }
}

pub async fn record(
    connection: &mut PgConnection,
    state: &AppState,
    admin: &SignedIn,
    action: &str,
    target: (&str, i64),
    detail: Option<Value>,
) -> sqlx::Result<()> {
    let mut event = actor_event(&admin.user, action, &admin.access_email, &admin.client);
    event.target_kind = Some(target.0);
    event.target_id = Some(target.1.to_string());
    event.detail = detail;
    audit::record(connection, &event, state.clock.now()).await
}

pub fn change(was: Value, now: &Value) -> Option<Value> {
    Some(json!({ "was": was, "now": now }))
}

pub async fn rebuild_catalogue(state: &AppState) {
    let (Some(sources), Ok(pool)) = (&state.sources, state.pool()) else {
        return;
    };
    if let Err(error) = state
        .catalogues
        .rebuild(pool, sources, state.clock.now())
        .await
    {
        tracing::warn!("the catalogue was not rebuilt after an admin change: {error}");
    }
}

pub async fn verify(
    state: &AppState,
    admin: &SignedIn,
    table: CostTable,
    kind: &str,
    id: i64,
) -> Result<(), ApiError> {
    let mut transaction = state.pool()?.begin().await?;
    let now = state.clock.now();
    if !cost_rows::verify(&mut transaction, table, id, admin.user.id, now).await? {
        return Err(ApiError::not_found());
    }
    let action = format!("{kind}_verified");
    record(&mut transaction, state, admin, &action, (kind, id), None).await?;
    transaction.commit().await?;
    rebuild_catalogue(state).await;
    Ok(())
}
