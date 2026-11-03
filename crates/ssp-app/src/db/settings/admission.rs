use crate::db::caller::Caller;
use crate::db::settings::{DEFAULT_QUOTA, MAX_QUEUED};
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection};
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

#[derive(FromRow)]
pub struct Account {
    pub active: bool,
    pub identity_matches: bool,
    pub quota: Option<i64>,
}

#[derive(FromRow)]
pub struct Snapshot {
    pub queue_limit: Json<Value>,
    pub quota: Json<Value>,
    pub queued: i64,
    pub storage_bytes: String,
    pub storage_known: bool,
    pub recent: i64,
    pub oldest: Option<OffsetDateTime>,
}

#[derive(Debug, thiserror::Error)]
pub enum Rejection {
    #[error("{0}")]
    Unconfigured(&'static str),
    #[error("{0}")]
    LimitReached(String),
    #[error("{message}")]
    RateLimited {
        message: &'static str,
        retry_after: u64,
    },
    #[error("{0}")]
    Invalid(String),
}

pub fn check(snapshot: &Snapshot, now: OffsetDateTime) -> Result<(), Rejection> {
    let queue_limit = snapshot
        .queue_limit
        .0
        .as_i64()
        .filter(|value| (1..=i64::from(i32::MAX)).contains(value))
        .ok_or(Rejection::Unconfigured(
            "max_queued_jobs_per_user is not configured as a positive int32",
        ))?;
    if snapshot.queued >= queue_limit {
        return Err(Rejection::LimitReached(format!(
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
            .ok_or(Rejection::Unconfigured(
                "storage quota is not a nonnegative int64 byte count or null",
            ))?;
        let bytes = snapshot
            .storage_bytes
            .parse::<u128>()
            .map_err(|error| Rejection::Invalid(error.to_string()))?;
        if bytes > quota as u128 {
            return Err(Rejection::LimitReached(format!(
                "this user's storage usage is {bytes} bytes; its quota is {quota} bytes"
            )));
        }
        if !snapshot.storage_known {
            return Err(Rejection::Unconfigured(
                "this user's storage usage is unknown, so its configured quota cannot admit new jobs",
            ));
        }
    }
    if snapshot.recent >= 30 {
        let oldest = snapshot
            .oldest
            .ok_or_else(|| Rejection::Invalid("the creation window has no oldest job".into()))?;
        let end = oldest
            .checked_add(Duration::minutes(1))
            .ok_or(Rejection::Unconfigured(
                "the job creation window is outside the clock range",
            ))?;
        let nanos = (end - now).whole_nanoseconds().max(1);
        let seconds = u64::try_from((nanos + 999_999_999) / 1_000_000_000)
            .map_err(|error| Rejection::Invalid(error.to_string()))?;
        return Err(Rejection::RateLimited {
            message: "this user has created 30 jobs in the last minute",
            retry_after: seconds,
        });
    }
    Ok(())
}

pub async fn account(
    connection: &mut PgConnection,
    caller: &Caller,
) -> sqlx::Result<Option<Account>> {
    sqlx::query_as(
        "select active, email = $2 as identity_matches, storage_quota_bytes as quota \
         from users where id = $1 for no key update",
    )
    .bind(caller.id)
    .bind(&caller.access_email)
    .fetch_optional(connection)
    .await
}

pub async fn snapshot(
    connection: &mut PgConnection,
    owner: Uuid,
    quota: Option<i64>,
    now: OffsetDateTime,
) -> sqlx::Result<Snapshot> {
    let since = now.checked_sub(Duration::minutes(1)).ok_or_else(|| {
        sqlx::Error::Protocol("job creation window is outside the clock range".into())
    })?;
    sqlx::query_as(
        "with owned as (select * from runs where owner_id = $1), recent as ( \
           select created_at from jobs where owner_id = $1 and created_at > $2 \
         ) select \
           coalesce((select value from settings where key = $3), 'null'::jsonb) as queue_limit, \
           coalesce(to_jsonb($4::bigint), (select value from settings where key = $5), \
                    'null'::jsonb) as quota, \
           (select count(*) from jobs where owner_id = $1 and status = 'queued') as queued, \
           (select coalesce(sum(results_bytes) filter (where results_bytes >= 0), 0)::text \
            from owned) as storage_bytes, \
           not exists (select 1 from owned where results_bytes < 0 \
                       or (status = 'done' and results_bytes is null)) \
           and not exists (select 1 from sweeps where owner_id = $1 and status = 'done') \
           and not exists (select 1 from analyses where owner_id = $1 and status = 'done') \
             as storage_known, \
           (select count(*) from recent) as recent, \
           (select min(created_at) from recent) as oldest",
    )
    .bind(owner)
    .bind(since)
    .bind(MAX_QUEUED)
    .bind(quota)
    .bind(DEFAULT_QUOTA)
    .fetch_one(connection)
    .await
}

pub async fn quota_of(
    connection: &mut PgConnection,
    owner: Uuid,
) -> sqlx::Result<Option<Option<i64>>> {
    sqlx::query_scalar("select storage_quota_bytes from users where id = $1 for no key update")
        .bind(owner)
        .fetch_optional(connection)
        .await
}
