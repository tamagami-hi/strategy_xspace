use crate::auth::session::SignedIn;
use crate::db::caller::Caller;
use crate::db::sessions;
use crate::db::settings::{self, admission};
use crate::http::AppState;
use crate::http::error::ApiError;
use sqlx::PgConnection;
use time::OffsetDateTime;

pub async fn admit(
    connection: &mut PgConnection,
    state: &AppState,
    signed: &SignedIn,
) -> Result<OffsetDateTime, ApiError> {
    settings::lock(connection).await?;
    let caller = Caller::of(signed);
    let account = admission::account(connection, &caller)
        .await?
        .ok_or_else(ApiError::session_expired)?;
    if !account.active {
        return Err(ApiError::account_disabled());
    }
    if !account.identity_matches {
        return Err(ApiError::identity_mismatch());
    }
    let session = sessions::locked(connection, &caller, &signed.session.id_hash)
        .await?
        .ok_or_else(ApiError::session_expired)?;
    let now = state.clock.now();
    if !session.live_at(now) {
        return Err(ApiError::session_expired());
    }
    let snapshot = admission::snapshot(connection, caller.id, account.quota, now).await?;
    admission::check(&snapshot, now).map_err(|rejection| match rejection {
        admission::Rejection::Unconfigured(message) => ApiError::unconfigured(message),
        admission::Rejection::LimitReached(message) => ApiError::limit_reached(message),
        admission::Rejection::RateLimited {
            message,
            retry_after,
        } => ApiError::rate_limited(message, retry_after),
        admission::Rejection::Invalid(message) => ApiError::internal(message),
    })?;
    Ok(now)
}
