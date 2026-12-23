use crate::db::jobs;
use crate::db::page::{Cursor, Page, PageRequest};
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection, PgPool};
use time::{Date, OffsetDateTime};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct NewRun<'a> {
    pub owner: Uuid,
    pub strategy_id: Uuid,
    pub strategy_version: i32,
    pub name: &'a str,
    pub date_from: Date,
    pub date_to: Date,
    pub data_mode: &'a str,
    pub bar_timeframe: Option<&'a str>,
    pub fill_model: &'a str,
    pub fill_delay_seconds: Option<i32>,
    pub capital_paise: Option<i64>,
    pub benchmark_sharpe: Option<f64>,
    pub brokerage_plan_id: Option<i64>,
    pub include_untrusted_days: bool,
    pub special_sessions: &'a str,
    pub candles: Option<Value>,
    pub holdout_spent: bool,
}

#[derive(Debug, Clone, PartialEq, FromRow)]
pub struct RunRow {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub owner_username: String,
    pub strategy_id: Uuid,
    pub strategy_name: String,
    pub strategy_version: i32,
    pub name: String,
    pub date_from: Date,
    pub date_to: Date,
    pub data_mode: String,
    pub bar_timeframe: Option<String>,
    pub fill_model: String,
    pub fill_delay_seconds: Option<i32>,
    pub capital_paise: Option<i64>,
    pub benchmark_sharpe: Option<f64>,
    pub brokerage_plan_id: Option<i64>,
    pub include_untrusted_days: bool,
    pub special_sessions: String,
    pub candles: Option<Json<Value>>,
    pub holdout_spent: bool,
    pub rate_table_as_of: Option<OffsetDateTime>,
    pub cost_rows_unverified: Option<bool>,
    pub status: String,
    pub current_adjustment_id: Option<Uuid>,
    pub sweep_id: Option<Uuid>,
    pub metrics: Option<Json<Value>>,
    pub days_total: Option<i32>,
    pub days_done: Option<i32>,
    pub error: Option<String>,
    pub created_at: OffsetDateTime,
    pub started_at: Option<OffsetDateTime>,
    pub finished_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cancelled {
    Cancelled,
    Asked,
    Finished,
    NotFound,
}

macro_rules! run_select {
    () => {
        "select r.id, r.owner_id, u.username as owner_username, r.strategy_id, s.name as strategy_name, \
         r.strategy_version, r.name, r.date_from, r.date_to, r.data_mode, r.bar_timeframe, \
         r.fill_model, r.fill_delay_seconds, r.capital_paise, r.benchmark_sharpe, r.brokerage_plan_id, \
         r.include_untrusted_days, r.special_sessions, r.candles, \
         r.holdout_spent, r.rate_table_as_of, r.cost_rows_unverified, r.status, r.current_adjustment_id, \
         r.sweep_id, r.metrics, r.days_total, r.days_done, r.error, r.created_at, r.started_at, \
         r.finished_at from runs r join users u on u.id = r.owner_id \
         join strategies s on s.id = r.strategy_id"
    };
}

pub async fn insert(
    connection: &mut PgConnection,
    run: &NewRun<'_>,
    now: OffsetDateTime,
) -> sqlx::Result<Uuid> {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into runs (id, owner_id, strategy_id, strategy_version, name, kind, date_from, \
         date_to, data_mode, bar_timeframe, fill_model, capital_paise, brokerage_plan_id, \
         include_untrusted_days, holdout_spent, status, created_at, benchmark_sharpe, \
         fill_delay_seconds, special_sessions, candles) values ($1, $2, $3, $4, $5, 'run', $6, $7, \
         $8, $9, $10, $11, $12, $13, $14, 'queued', $15, $16, $17, $18, $19)",
    )
    .bind(id)
    .bind(run.owner)
    .bind(run.strategy_id)
    .bind(run.strategy_version)
    .bind(run.name)
    .bind(run.date_from)
    .bind(run.date_to)
    .bind(run.data_mode)
    .bind(run.bar_timeframe)
    .bind(run.fill_model)
    .bind(run.capital_paise)
    .bind(run.brokerage_plan_id)
    .bind(run.include_untrusted_days)
    .bind(run.holdout_spent)
    .bind(now)
    .bind(run.benchmark_sharpe)
    .bind(run.fill_delay_seconds)
    .bind(run.special_sessions)
    .bind(run.candles.as_ref().map(Json))
    .execute(connection)
    .await?;
    Ok(id)
}

pub async fn by_id(pool: &PgPool, id: Uuid) -> sqlx::Result<Option<RunRow>> {
    sqlx::query_as(concat!(run_select!(), " where r.id = $1"))
        .bind(id)
        .fetch_optional(pool)
        .await
}

pub async fn still_there(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<bool> {
    let found: Option<Uuid> = sqlx::query_scalar("select id from runs where id = $1 for key share")
        .bind(id)
        .fetch_optional(connection)
        .await?;
    Ok(found.is_some())
}

pub async fn list(
    pool: &PgPool,
    owner: Uuid,
    strategy: Option<Uuid>,
    status: Option<&str>,
    request: &PageRequest,
) -> sqlx::Result<Page<RunRow>> {
    let (after_at, after_id) = request.after();
    let rows: Vec<RunRow> = sqlx::query_as(concat!(
        run_select!(),
        " where r.owner_id = $1 and r.kind = 'run' and ($2::uuid is null or r.strategy_id = $2) \
         and ($3::text is null or r.status = $3) and (r.created_at, r.id) > ($4, $5) \
         order by r.created_at, r.id limit $6"
    ))
    .bind(owner)
    .bind(strategy)
    .bind(status)
    .bind(after_at)
    .bind(after_id)
    .bind(request.fetch_limit())
    .fetch_all(pool)
    .await?;
    let total: i64 = sqlx::query_scalar(
        "select count(*) from runs where owner_id = $1 and kind = 'run' \
         and ($2::uuid is null or strategy_id = $2) and ($3::text is null or status = $3)",
    )
    .bind(owner)
    .bind(strategy)
    .bind(status)
    .fetch_one(pool)
    .await?;
    Ok(Page::from_rows(rows, request, total, |row| Cursor {
        at: row.created_at,
        id: row.id,
    }))
}

pub async fn holdout_touching<'e>(
    executor: impl sqlx::PgExecutor<'e>,
    strategy: Uuid,
    from: Date,
    to: Date,
    spending: Option<Uuid>,
) -> sqlx::Result<Option<(Date, Date)>> {
    sqlx::query_as(
        "select from_date, to_date from holdouts where strategy_id = $1 and spent_at is null \
         and from_date <= $3 and to_date >= $2 and ($4::uuid is null or id <> $4) \
         order by from_date limit 1",
    )
    .bind(strategy)
    .bind(from)
    .bind(to)
    .bind(spending)
    .fetch_optional(executor)
    .await
}

pub async fn family_trials_before(pool: &PgPool, run: &RunRow) -> sqlx::Result<i64> {
    sqlx::query_scalar(
        "select count(*) from trial_ledger where strategy_id = $1 and created_at < $2",
    )
    .bind(run.strategy_id)
    .bind(run.created_at)
    .fetch_one(pool)
    .await
}

pub async fn has_adjustment(pool: &PgPool, run: Uuid, adjustment: Uuid) -> sqlx::Result<bool> {
    sqlx::query_scalar(
        "select exists (select 1 from run_adjustments where id = $2 and run_id = $1)",
    )
    .bind(run)
    .bind(adjustment)
    .fetch_one(pool)
    .await
}

pub async fn adjustment_metrics(pool: &PgPool, adjustment: Uuid) -> sqlx::Result<Option<Value>> {
    let metrics: Option<Json<Value>> =
        sqlx::query_scalar("select metrics from run_adjustments where id = $1")
            .bind(adjustment)
            .fetch_optional(pool)
            .await?;
    Ok(metrics.map(|metrics| metrics.0))
}

pub async fn analyses(
    pool: &PgPool,
    run: Uuid,
) -> sqlx::Result<Vec<(Uuid, Option<Uuid>, String, String)>> {
    sqlx::query_as(
        "select id, adjustment_id, kind, status from analyses \
         where subject_kind = 'run' and $1 = any(subject_ids) order by created_at, id",
    )
    .bind(run)
    .fetch_all(pool)
    .await
}

pub async fn mark_running(
    connection: &mut PgConnection,
    id: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query(
        "update runs set status = 'running', started_at = coalesce(started_at, $2) where id = $1",
    )
    .bind(id)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn mark_queued(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("update runs set status = 'queued', days_done = null where id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn mark_ended(
    connection: &mut PgConnection,
    id: Uuid,
    status: &str,
    error: Option<&str>,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query("update runs set status = $2, error = $3, finished_at = $4 where id = $1")
        .bind(id)
        .bind(status)
        .bind(error)
        .bind(now)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn mark_done(
    connection: &mut PgConnection,
    id: Uuid,
    summary: &Value,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    let days = summary["days_total"].as_i64().map(|days| days as i32);
    sqlx::query(
        "update runs set status = 'done', finished_at = $2, metrics = $3, days_total = $4, \
         days_done = $4, cost_rows_unverified = $5, cost_table_as_of = coalesce(started_at, $2), \
         results_bytes = $6, error = null where id = $1",
    )
    .bind(id)
    .bind(now)
    .bind(&summary["metrics"])
    .bind(days)
    .bind(summary["cost_rows_unverified"].as_bool())
    .bind(summary["results_bytes"].as_i64())
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn make_current(
    connection: &mut PgConnection,
    id: Uuid,
    adjustment: Uuid,
) -> sqlx::Result<()> {
    sqlx::query("update runs set current_adjustment_id = $2 where id = $1")
        .bind(id)
        .bind(adjustment)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn add_results_bytes(
    connection: &mut PgConnection,
    caller: &crate::db::caller::Caller,
    id: Uuid,
    bytes: i64,
) -> sqlx::Result<bool> {
    let updated = sqlx::query(
        "update runs set results_bytes = results_bytes + $3 where id = $1 and owner_id = $2",
    )
    .bind(id)
    .bind(caller.id)
    .bind(bytes)
    .execute(connection)
    .await?;
    Ok(updated.rows_affected() == 1)
}

pub async fn set_progress(pool: &PgPool, id: Uuid, done: u32, total: u32) -> sqlx::Result<()> {
    sqlx::query("update runs set days_done = $2, days_total = $3 where id = $1")
        .bind(id)
        .bind(done as i32)
        .bind(total as i32)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn cancel(
    connection: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
    now: OffsetDateTime,
) -> sqlx::Result<Cancelled> {
    let found: Option<(Uuid, String)> = sqlx::query_as(
        "select j.id, j.status from runs r join jobs j on j.kind = 'builder_run' \
         and j.target->>'run_id' = r.id::text where r.id = $1 and r.owner_id = $2 \
         for update of j",
    )
    .bind(id)
    .bind(owner)
    .fetch_optional(&mut *connection)
    .await?;
    let Some((job, status)) = found else {
        return Ok(Cancelled::NotFound);
    };
    match status.as_str() {
        "queued" | "claimed" => {
            jobs::cancel_unstarted(&mut *connection, job, now).await?;
            sqlx::query("update runs set status = 'cancelled', finished_at = $2 where id = $1")
                .bind(id)
                .bind(now)
                .execute(connection)
                .await?;
            Ok(Cancelled::Cancelled)
        }
        "running" => {
            jobs::ask_to_stop(connection, job).await?;
            Ok(Cancelled::Asked)
        }
        _ => Ok(Cancelled::Finished),
    }
}
