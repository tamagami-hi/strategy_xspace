use crate::db::caller::Caller;
use crate::db::settings::{DEFAULT_QUOTA, MAX_QUEUED};
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection};
use time::{Duration, OffsetDateTime};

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
    caller: &Caller,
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
    .bind(caller.id)
    .bind(since)
    .bind(MAX_QUEUED)
    .bind(quota)
    .bind(DEFAULT_QUOTA)
    .fetch_one(connection)
    .await
}
