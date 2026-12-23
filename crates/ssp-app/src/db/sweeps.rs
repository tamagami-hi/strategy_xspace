use crate::db::jobs;
use crate::db::page::{Cursor, Order, Page, PageRequest};
use crate::db::runs::{Cancelled, NewRun};
use serde_json::Value;
use sqlx::types::Json;
use sqlx::{FromRow, PgConnection, PgPool};
use ssp_core::metrics::counted::{TradeUnit, unit_of};
use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Debug, Clone, FromRow)]
pub struct SweepRow {
    pub id: Uuid,
    pub owner_id: Uuid,
    pub owner_username: String,
    pub strategy_id: Uuid,
    pub strategy_name: String,
    pub strategy_version: i32,
    pub kind: String,
    pub search: String,
    pub parameters: Json<Value>,
    pub samples: Option<i32>,
    pub seed: Option<String>,
    pub split: Option<Json<Value>>,
    pub objective: String,
    pub run_fields: Json<Value>,
    pub special_sessions: String,
    pub trials_total: i32,
    pub trials_done: i32,
    pub status: String,
    pub lifetime_trials: i64,
    pub analysis_id: Option<Uuid>,
    pub created_at: OffsetDateTime,
    pub finished_at: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, FromRow)]
pub struct TrialRow {
    pub id: Uuid,
    pub trial_index: i32,
    pub parameters: Option<Json<Value>>,
    pub metrics: Option<Json<Value>>,
    pub is_oos: Option<bool>,
    pub window_index: Option<i32>,
    pub status: String,
}

impl TrialRow {
    pub fn unit(&self) -> TradeUnit {
        self.metrics
            .as_ref()
            .map_or(TradeUnit::Legs, |metrics| unit_of(&metrics.0))
    }
}

pub struct NewSweep<'a> {
    pub id: Uuid,
    pub kind: &'a str,
    pub search: &'a str,
    pub parameters: &'a Value,
    pub samples: Option<i32>,
    pub seed: Option<&'a str>,
    pub split: Option<&'a Value>,
    pub objective: &'a str,
    pub run_fields: &'a Value,
    pub trials_total: i32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewTrial {
    pub index: i32,
    pub parameters: Value,
    pub is_oos: Option<bool>,
    pub window: Option<i32>,
}

macro_rules! sweep_select {
    () => {
        "select w.id, w.owner_id, u.username as owner_username, w.strategy_id, \
         s.name as strategy_name, w.strategy_version, \
         w.kind, w.search, w.parameters, w.samples, w.seed::text as seed, w.split, w.objective, \
         w.run_fields, w.special_sessions, w.trials_total, w.trials_done, w.status, \
         (select coalesce(sum(f.trials_total), 0)::bigint from family_trial_counts f \
          where f.strategy_id = w.strategy_id) as lifetime_trials, \
         (select a.id from analyses a where a.subject_kind = 'sweep' \
          and w.id = any(a.subject_ids) order by a.created_at desc, a.id desc limit 1) \
         as analysis_id, \
         w.created_at, w.finished_at from sweeps w join strategies s on s.id = w.strategy_id \
         join users u on u.id = w.owner_id"
    };
}

macro_rules! trial_select {
    () => {
        "select id, trial_index, parameters, metrics, is_oos, window_index, status from runs "
    };
}

pub async fn insert(
    connection: &mut PgConnection,
    sweep: &NewSweep<'_>,
    run: &NewRun<'_>,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query(
        "insert into sweeps (id, owner_id, strategy_id, strategy_version, kind, search, \
         parameters, samples, seed, split, objective, run_fields, trials_total, trials_done, \
         status, created_at, special_sessions) values ($1, $2, $3, $4, $5, $6, $7, $8, \
         $9::numeric, $10, $11, $12, $13, 0, 'queued', $14, $15)",
    )
    .bind(sweep.id)
    .bind(run.owner)
    .bind(run.strategy_id)
    .bind(run.strategy_version)
    .bind(sweep.kind)
    .bind(sweep.search)
    .bind(sweep.parameters)
    .bind(sweep.samples)
    .bind(sweep.seed)
    .bind(sweep.split)
    .bind(sweep.objective)
    .bind(sweep.run_fields)
    .bind(sweep.trials_total)
    .bind(now)
    .bind(run.special_sessions)
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn insert_trials(
    connection: &mut PgConnection,
    sweep: Uuid,
    run: &NewRun<'_>,
    trials: &[NewTrial],
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    let ids: Vec<Uuid> = trials.iter().map(|_| Uuid::now_v7()).collect();
    let indexes: Vec<i32> = trials.iter().map(|trial| trial.index).collect();
    let name = |index: &i32| format!("{} / trial {index}", run.name);
    let names: Vec<String> = indexes.iter().map(name).collect();
    let chosen = trials.iter().map(|trial| Json(trial.parameters.clone()));
    let parameters: Vec<Json<Value>> = chosen.collect();
    let is_oos: Vec<Option<bool>> = trials.iter().map(|trial| trial.is_oos).collect();
    let windows: Vec<Option<i32>> = trials.iter().map(|trial| trial.window).collect();
    sqlx::query(
        "insert into runs (id, owner_id, strategy_id, strategy_version, name, kind, date_from, \
         date_to, data_mode, bar_timeframe, fill_model, capital_paise, brokerage_plan_id, \
         include_untrusted_days, status, sweep_id, trial_index, parameters, is_oos, window_index, \
         created_at, fill_delay_seconds, special_sessions, candles) select t.id, $1, $2, $3, \
         t.name, 'trial', $4, $5, $6, $7, $8, $9, $10, $11, 'queued', $12, t.trial_index, \
         t.parameters, t.is_oos, t.window_index, $13, $20, $21, $22 \
         from unnest($14::uuid[], $15::text[], $16::int[], $17::jsonb[], $18::bool[], $19::int[]) \
         as t (id, name, trial_index, parameters, is_oos, window_index)",
    )
    .bind(run.owner)
    .bind(run.strategy_id)
    .bind(run.strategy_version)
    .bind(run.date_from)
    .bind(run.date_to)
    .bind(run.data_mode)
    .bind(run.bar_timeframe)
    .bind(run.fill_model)
    .bind(run.capital_paise)
    .bind(run.brokerage_plan_id)
    .bind(run.include_untrusted_days)
    .bind(sweep)
    .bind(now)
    .bind(&ids)
    .bind(&names)
    .bind(&indexes)
    .bind(&parameters)
    .bind(&is_oos)
    .bind(&windows)
    .bind(run.fill_delay_seconds)
    .bind(run.special_sessions)
    .bind(run.candles.as_ref().map(Json))
    .execute(connection)
    .await?;
    Ok(())
}

pub async fn by_id(pool: &PgPool, id: Uuid) -> sqlx::Result<Option<SweepRow>> {
    sqlx::query_as(concat!(sweep_select!(), " where w.id = $1"))
        .bind(id)
        .fetch_optional(pool)
        .await
}

const OLDEST_FIRST: &str = concat!(
    sweep_select!(),
    " where w.owner_id = $1 and ($2::uuid is null or w.strategy_id = $2) \
     and ($3::timestamptz is null or (w.created_at, w.id) > ($3, $4::uuid)) \
     order by w.created_at, w.id limit $5"
);

const NEWEST_FIRST: &str = concat!(
    sweep_select!(),
    " where w.owner_id = $1 and ($2::uuid is null or w.strategy_id = $2) \
     and ($3::timestamptz is null or (w.created_at, w.id) < ($3, $4::uuid)) \
     order by w.created_at desc, w.id desc limit $5"
);

pub async fn list(
    pool: &PgPool,
    owner: Uuid,
    strategy: Option<Uuid>,
    order: Order,
    request: &PageRequest,
) -> sqlx::Result<Page<SweepRow>> {
    let rows: Vec<SweepRow> = sqlx::query_as(order.either(OLDEST_FIRST, NEWEST_FIRST))
        .bind(owner)
        .bind(strategy)
        .bind(request.cursor.map(|cursor| cursor.at))
        .bind(request.cursor.map(|cursor| cursor.id))
        .bind(request.fetch_limit())
        .fetch_all(pool)
        .await?;
    let total: i64 = sqlx::query_scalar(
        "select count(*) from sweeps where owner_id = $1 \
         and ($2::uuid is null or strategy_id = $2)",
    )
    .bind(owner)
    .bind(strategy)
    .fetch_one(pool)
    .await?;
    let page = Page::from_rows(rows, request, total, |row| Cursor {
        at: row.created_at,
        id: row.id,
    });
    Ok(order.tagged(page))
}

pub async fn trials(pool: &PgPool, sweep: Uuid) -> sqlx::Result<Vec<TrialRow>> {
    sqlx::query_as(concat!(
        trial_select!(),
        "where sweep_id = $1 order by trial_index"
    ))
    .bind(sweep)
    .fetch_all(pool)
    .await
}

pub async fn set_parameters(pool: &PgPool, trial: Uuid, parameters: &Value) -> sqlx::Result<()> {
    sqlx::query("update runs set parameters = $2 where id = $1")
        .bind(trial)
        .bind(parameters)
        .execute(pool)
        .await?;
    Ok(())
}

pub async fn owner_of(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("select owner_id from sweeps where id = $1")
        .bind(id)
        .fetch_optional(connection)
        .await
}

pub async fn of_run(connection: &mut PgConnection, run: Uuid) -> sqlx::Result<Option<Uuid>> {
    sqlx::query_scalar("select sweep_id from runs where id = $1")
        .bind(run)
        .fetch_optional(connection)
        .await
        .map(Option::flatten)
}

pub async fn mark_running(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("update sweeps set status = 'running' where id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn mark_queued(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("update sweeps set status = 'queued' where id = $1")
        .bind(id)
        .execute(connection)
        .await?;
    Ok(())
}

pub async fn count_trial(connection: &mut PgConnection, id: Uuid) -> sqlx::Result<()> {
    sqlx::query("update sweeps set trials_done = trials_done + 1 where id = $1")
        .bind(id)
        .execute(connection)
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
        "select j.id, j.status from sweeps s join jobs j on j.kind in ('sweep', 'walk_forward') \
         and j.target->>'sweep_id' = s.id::text where s.id = $1 and s.owner_id = $2 \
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
            end(connection, id, "cancelled", None, 0, now).await?;
            Ok(Cancelled::Cancelled)
        }
        "running" => {
            jobs::ask_to_stop(connection, job).await?;
            Ok(Cancelled::Asked)
        }
        _ => Ok(Cancelled::Finished),
    }
}

pub async fn end(
    connection: &mut PgConnection,
    id: Uuid,
    status: &str,
    error: Option<&str>,
    bytes: i64,
    now: OffsetDateTime,
) -> sqlx::Result<()> {
    sqlx::query(
        "update sweeps set status = $2, finished_at = $3, results_bytes = $4 where id = $1",
    )
    .bind(id)
    .bind(status)
    .bind(now)
    .bind(bytes)
    .execute(&mut *connection)
    .await?;
    sqlx::query(
        "update runs set status = $2, error = $3, finished_at = $4, results_bytes = 0 \
         where sweep_id = $1 and status = 'queued'",
    )
    .bind(id)
    .bind(status)
    .bind(error)
    .bind(now)
    .execute(connection)
    .await?;
    Ok(())
}
