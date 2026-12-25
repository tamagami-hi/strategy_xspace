use crate::config::Limits;
use crate::db::key_page::KeyPage;
use crate::db::page::Page;
use crate::jobs::queue::CLAIM_LOCK;
use serde_json::{Value, json};
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection, PgExecutor, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

pub mod admission;

pub const MAX_JOBS_PER_USER: &str = "max_jobs_per_user";
pub const MAX_BUILDER_JOBS: &str = "max_builder_jobs";
pub const MAX_ANALYSIS_JOBS: &str = "max_analysis_jobs";
pub const CACHE_BUDGET: &str = "cache_budget_gib";
pub const DEFAULT_QUOTA: &str = "default_user_quota_bytes";
pub const MAX_REPLAYS: &str = "max_replays_per_user";
pub const MAX_TRIALS: &str = "max_trials_per_sweep";
pub const MAX_QUEUED: &str = "max_queued_jobs_per_user";
pub const MARKET_HOURS_HOLD: &str = "market_hours_hold";
pub const MCP_ENABLED: &str = "mcp_enabled";
pub const MCP_MAX_CLIENTS: &str = "mcp_max_clients";
pub const STOCK_OPTION_ROWS: &str = "stock_option_rows_seeded";
pub const NSE_LOTS_REREAD: &str = "nse_lots_reread";
pub const NSE_FREEZES_READ: &str = "nse_freezes_read";
pub const NSE_TICKS_READ: &str = "nse_ticks_read";
pub const JOB_ROOM: &str = "job_room";
pub const BUILDER_MEMORY: &str = "builder_job_memory_mib";
pub const CHARGES_LOOKED_AT: &str = "charges_looked_at:";
pub const SWEEP_THREADS_CANDLES: &str = "sweep_threads_candles";
pub const SWEEP_THREADS_SECONDS: &str = "sweep_threads_seconds";
pub const THREAD_KEYS: [&str; 2] = [SWEEP_THREADS_CANDLES, SWEEP_THREADS_SECONDS];
pub const MOST_THREADS: i64 = 64;
pub const PROFILE_KEYS: [&str; 2] = [BUILDER_MEMORY, JOB_ROOM];
pub const DEFAULT_QUEUED: i64 = 50;
pub const KEYS: [&str; 13] = [
    CACHE_BUDGET,
    DEFAULT_QUOTA,
    MARKET_HOURS_HOLD,
    MAX_ANALYSIS_JOBS,
    MAX_BUILDER_JOBS,
    MAX_JOBS_PER_USER,
    MAX_QUEUED,
    MAX_REPLAYS,
    MAX_TRIALS,
    MCP_ENABLED,
    MCP_MAX_CLIENTS,
    SWEEP_THREADS_CANDLES,
    SWEEP_THREADS_SECONDS,
];

pub async fn cache_budget_gib<'e>(executor: impl PgExecutor<'e>) -> sqlx::Result<Option<i64>> {
    count(executor, CACHE_BUDGET).await
}

pub async fn count<'e>(executor: impl PgExecutor<'e>, key: &str) -> sqlx::Result<Option<i64>> {
    let value: Option<Json<Value>> =
        sqlx::query_scalar("select value from settings where key = $1")
            .bind(key)
            .fetch_optional(executor)
            .await?;
    Ok(value.and_then(|value| value.0.as_i64()))
}

async fn is_true<'e>(executor: impl PgExecutor<'e>, key: &str) -> sqlx::Result<bool> {
    let value: Option<Json<Value>> =
        sqlx::query_scalar("select value from settings where key = $1")
            .bind(key)
            .fetch_optional(executor)
            .await?;
    Ok(value.is_some_and(|value| value.0 == Value::Bool(true)))
}

pub async fn market_hours_hold<'e>(executor: impl PgExecutor<'e>) -> sqlx::Result<bool> {
    is_true(executor, MARKET_HOURS_HOLD).await
}

pub async fn mcp_enabled<'e>(executor: impl PgExecutor<'e>) -> sqlx::Result<bool> {
    is_true(executor, MCP_ENABLED).await
}

pub async fn mcp_max_clients<'e>(executor: impl PgExecutor<'e>) -> sqlx::Result<Option<i64>> {
    count(executor, MCP_MAX_CLIENTS).await
}

pub async fn stock_option_rows_seeded<'e>(executor: impl PgExecutor<'e>) -> sqlx::Result<bool> {
    is_true(executor, STOCK_OPTION_ROWS).await
}

pub async fn nse_lots_reread<'e>(executor: impl PgExecutor<'e>) -> sqlx::Result<bool> {
    is_true(executor, NSE_LOTS_REREAD).await
}

pub async fn nse_freezes_read<'e>(executor: impl PgExecutor<'e>) -> sqlx::Result<bool> {
    is_true(executor, NSE_FREEZES_READ).await
}

pub async fn nse_ticks_read<'e>(executor: impl PgExecutor<'e>) -> sqlx::Result<bool> {
    is_true(executor, NSE_TICKS_READ).await
}

pub async fn set_true(
    connection: &mut PgConnection,
    key: &str,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into settings (key, value, updated_at) values ($1, 'true'::jsonb, $2) \
         on conflict (key) do update set value = excluded.value, updated_by = null, \
         updated_at = excluded.updated_at",
    )
    .bind(key)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn seed_cache_budget(pool: &PgPool, gib: i64) -> sqlx::Result<u64> {
    let seeded = sqlx::query(
        "insert into settings (key, value) values ($1, $2) on conflict (key) do nothing",
    )
    .bind(CACHE_BUDGET)
    .bind(json!(gib))
    .execute(pool)
    .await?;
    Ok(seeded.rows_affected())
}

pub fn quota_bytes(value: &Value) -> Option<Option<i64>> {
    if value.is_null() {
        return Some(None);
    }
    value.as_i64().filter(|bytes| *bytes >= 0).map(Some)
}

#[derive(Debug, FromRow)]
pub struct SettingRow {
    pub key: String,
    pub value: Json<Value>,
    pub updated_by: Option<Uuid>,
    pub updated_by_username: Option<String>,
    pub updated_at: Option<OffsetDateTime>,
}

pub async fn seed_limits(pool: &PgPool, limits: &Limits) -> sqlx::Result<u64> {
    let mut seeded = 0;
    for (key, value) in [
        (MAX_JOBS_PER_USER, limits.jobs_per_user),
        (MAX_BUILDER_JOBS, limits.builder_jobs),
        (MAX_ANALYSIS_JOBS, limits.analysis_jobs),
    ] {
        seeded += sqlx::query(
            "insert into settings (key, value) values ($1, $2) on conflict (key) do nothing",
        )
        .bind(key)
        .bind(json!(value))
        .execute(pool)
        .await?
        .rows_affected();
    }
    Ok(seeded)
}

pub async fn seed_admin_settings(pool: &PgPool, replays: i64, trials: i64) -> sqlx::Result<u64> {
    let mut seeded = 0;
    for (key, value) in [
        (MAX_REPLAYS, json!(replays)),
        (MAX_TRIALS, json!(trials)),
        (MAX_QUEUED, json!(DEFAULT_QUEUED)),
        (DEFAULT_QUOTA, Value::Null),
    ] {
        seeded += sqlx::query(
            "insert into settings (key, value) values ($1, $2) on conflict (key) do nothing",
        )
        .bind(key)
        .bind(value)
        .execute(pool)
        .await?
        .rows_affected();
    }
    Ok(seeded)
}

const ROWS: &str = "select known.key, coalesce(s.value, 'null'::jsonb) as value, s.updated_by, \
    u.username as updated_by_username, s.updated_at from (select unnest($1::text[]) \
    union select key from settings where key = any($2)) as known(key) \
    left join settings s on s.key = known.key left join users u on u.id = s.updated_by";

pub fn is_listed(key: &str) -> bool {
    KEYS.contains(&key) || PROFILE_KEYS.contains(&key)
}

pub async fn snapshot<'e>(executor: impl PgExecutor<'e>) -> sqlx::Result<Vec<SettingRow>> {
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{ROWS} order by known.key")))
        .bind(KEYS.as_slice())
        .bind(PROFILE_KEYS.as_slice())
        .fetch_all(executor)
        .await
}

pub async fn list(pool: &PgPool, page: &KeyPage) -> sqlx::Result<Page<SettingRow>> {
    let rows = sqlx::query_as(sqlx::AssertSqlSafe(format!(
        "{ROWS} where ($3::text is null or known.key > $3) order by known.key limit $4"
    )))
    .bind(KEYS.as_slice())
    .bind(PROFILE_KEYS.as_slice())
    .bind(page.after.as_deref())
    .bind(page.fetch_limit())
    .fetch_all(pool)
    .await?;
    let profiled: i64 = sqlx::query_scalar("select count(*) from settings where key = any($1)")
        .bind(PROFILE_KEYS.as_slice())
        .fetch_one(pool)
        .await?;
    let total = KEYS.len() as i64 + profiled;
    Ok(page.finish(rows, total, |row: &SettingRow| row.key.clone()))
}

pub async fn lock(connection: &mut PgConnection) -> sqlx::Result<()> {
    sqlx::query("select pg_advisory_xact_lock($1)")
        .bind(CLAIM_LOCK)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn keep(
    connection: &mut PgConnection,
    key: &str,
    value: &Value,
    actor: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into settings (key, value, updated_by, updated_at) values ($1, $2, $3, $4) \
        on conflict (key) do update set value = excluded.value, updated_by = excluded.updated_by, \
        updated_at = excluded.updated_at",
    )
    .bind(key)
    .bind(value)
    .bind(actor)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn set(
    connection: &mut PgConnection,
    key: &str,
    value: &Value,
    actor: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<SettingRow> {
    keep(connection, key, value, actor, now).await?;
    sqlx::query_as(sqlx::AssertSqlSafe(format!("{ROWS} where known.key = $3")))
        .bind(KEYS.as_slice())
        .bind(PROFILE_KEYS.as_slice())
        .bind(key)
        .fetch_one(connection)
        .await
}
