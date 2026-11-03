use crate::auth::session::SignedIn;
use crate::db::caller::Caller;
use crate::db::sessions;
use crate::db::settings::{self, admission};
use crate::http::AppState;
use crate::http::error::ApiError;
use sqlx::PgConnection;
use time::{Duration, OffsetDateTime};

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
    let snapshot = admission::snapshot(connection, &caller, account.quota, now).await?;
    let queue_limit = snapshot
        .queue_limit
        .0
        .as_i64()
        .filter(|value| (1..=i64::from(i32::MAX)).contains(value))
        .ok_or_else(|| {
            ApiError::unconfigured("max_queued_jobs_per_user is not configured as a positive int32")
        })?;
    if snapshot.queued >= queue_limit {
        return Err(ApiError::limit_reached(format!(
            "this user has {} queued jobs; max_queued_jobs_per_user is {queue_limit}",
            snapshot.queued
        )));
    }
    if !snapshot.quota.0.is_null() {
        let quota = snapshot
            .quota
            .0
            .as_i64()
            .filter(|value| *value >= 0)
            .ok_or_else(|| {
                ApiError::unconfigured(
                    "storage quota is not a nonnegative int64 byte count or null",
                )
            })?;
        let bytes = snapshot
            .storage_bytes
            .parse::<u128>()
            .map_err(ApiError::internal)?;
        if bytes > quota as u128 {
            return Err(ApiError::limit_reached(format!(
                "this user's storage usage is {bytes} bytes; its quota is {quota} bytes"
            )));
        }
        if !snapshot.storage_known {
            return Err(ApiError::unconfigured(
                "this user's storage usage is unknown, so its configured quota cannot admit new jobs",
            ));
        }
    }
    if snapshot.recent >= 30 {
        let oldest = snapshot
            .oldest
            .ok_or_else(|| ApiError::internal("the creation window has no oldest job"))?;
        let end = oldest.checked_add(Duration::minutes(1)).ok_or_else(|| {
            ApiError::unconfigured("the job creation window is outside the clock range")
        })?;
        let nanos = (end - now).whole_nanoseconds().max(1);
        let seconds =
            u64::try_from((nanos + 999_999_999) / 1_000_000_000).map_err(ApiError::internal)?;
        return Err(ApiError::rate_limited(
            "this user has created 30 jobs in the last minute",
            seconds,
        ));
    }
    Ok(now)
}
