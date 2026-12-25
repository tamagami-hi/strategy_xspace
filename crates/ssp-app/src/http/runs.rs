use crate::admin::users::ordered_request;
use crate::auth::login::unix_ms;
use crate::auth::session::SignedIn;
use crate::db::caller::{self, Caller, ReadAs};
use crate::db::page::{Order, Page, PageQuery};
use crate::db::run_list::{self, Listed};
use crate::db::runs::{self, Cancelled, RunRow};
use crate::db::strategies;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids, Params};
use crate::http::jobs;
use crate::http::run_setup::{NewRunBody, Prepared, new_run, prepared, still_clear};
use crate::jobs::builder::DTE_FILTER_NOT_APPLIED;
use crate::jobs::hold;
use crate::jobs::queue::{self, Kind};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
use ssp_core::backtest::input::FillModel;
use uuid::Uuid;

#[derive(Debug, Default, Deserialize)]
pub struct ListQuery {
    pub strategy_id: Option<Uuid>,
    pub status: Option<String>,
    pub owner_id: Option<Uuid>,
    pub q: Option<String>,
    pub order: Option<Order>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

pub async fn create(
    State(state): State<AppState>,
    signed: SignedIn,
    Body(body): Body<NewRunBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let pool = state.pool()?;
    let caller = Caller::of(&signed);
    let prepared = prepared(&state, &caller, &body).await?;
    let mut transaction = pool.begin().await?;
    let mut queued = queued(&mut transaction, (&state, &signed), &body, &prepared).await?;
    transaction.commit().await?;
    queued["starts_after_ts"] = starts_after(&state).await?;
    Ok((StatusCode::ACCEPTED, Json(queued)))
}

pub(crate) async fn queued(
    transaction: &mut PgConnection,
    (state, signed): (&AppState, &SignedIn),
    body: &NewRunBody,
    prepared: &Prepared,
) -> Result<Value, ApiError> {
    let owner = signed.user.id;
    let run = new_run(body, prepared, owner);
    let now = crate::http::limits::admission::admit(transaction, state, signed).await?;
    still_clear(transaction, &run, None).await?;
    let run_id = runs::insert(transaction, &run, now).await?;
    let mut target = json!({ "run_id": run_id });
    if prepared.not_applied {
        target[DTE_FILTER_NOT_APPLIED] = json!(true);
    }
    let job = queue::enqueue(transaction, Some(owner), Kind::BuilderRun, &target, now).await?;
    let position = queue::ahead_of(transaction, job.id).await?;
    Ok(json!({
        "run_id": run_id,
        "job_id": job.id,
        "position_in_queue": position,
    }))
}

pub(crate) async fn starts_after(state: &AppState) -> Result<Value, ApiError> {
    let hold = hold::current(state.pool()?, state.clock.now())
        .await
        .map_err(ApiError::internal)?;
    Ok(json!(hold.starts_after().map(unix_ms)))
}

fn fill_delay_of(row: &RunRow) -> u32 {
    let own = || FillModel::from_name(&row.fill_model).map_or(0, FillModel::own_delay);
    row.fill_delay_seconds
        .map_or_else(own, |seconds| seconds.unsigned_abs())
}

fn strategy_view(row: &RunRow) -> Value {
    json!({ "id": row.strategy_id, "name": row.strategy_name, "version": row.strategy_version })
}

fn summary(row: &RunRow) -> Value {
    json!({
        "id": row.id,
        "name": row.name,
        "strategy": strategy_view(row),
        "date_from": row.date_from.to_string(),
        "date_to": row.date_to.to_string(),
        "status": row.status,
        "days_done": row.days_done,
        "days_total": row.days_total,
        "metrics": row.metrics.as_ref().map(|metrics| &metrics.0),
    })
}

fn dated(row: &RunRow) -> Value {
    let mut run = summary(row);
    run["data_mode"] = json!(row.data_mode);
    run["bar_timeframe"] = json!(row.bar_timeframe);
    run["created_ts"] = json!(unix_ms(row.created_at));
    run["started_ts"] = json!(row.started_at.map(unix_ms));
    run["finished_ts"] = json!(row.finished_at.map(unix_ms));
    run
}

pub async fn list(
    State(state): State<AppState>,
    signed: SignedIn,
    Params(query): Params<ListQuery>,
) -> Result<Json<Page<Value>>, ApiError> {
    let caller = Caller::of(&signed);
    let owner = caller::list_owner(&caller, query.owner_id).ok_or_else(ApiError::not_found)?;
    let page = PageQuery {
        limit: query.limit,
        cursor: query.cursor,
    };
    let order = query.order.unwrap_or_default();
    let request = ordered_request(page, order)?;
    let listed = Listed {
        strategy: query.strategy_id,
        status: query.status.as_deref(),
        named: query.q.as_deref(),
    };
    let rows = run_list::list(state.pool()?, owner, listed, order, &request).await?;
    let shown = query
        .order
        .map_or(summary as fn(&RunRow) -> Value, |_| dated);
    Ok(Json(rows.map(|row| shown(&row))))
}

pub async fn read(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let pool = state.pool()?;
    let now = state.clock.now();
    let caller = Caller::of(&signed);
    let read_as = caller::run(pool, &caller, id, now)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let row = runs::by_id(pool, id)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let version = strategies::version(pool, row.strategy_id, row.strategy_version)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let hold = hold::current(pool, now).await.map_err(ApiError::internal)?;
    let job = queue::for_run(pool, id).await?;
    let analyses: Vec<Value> = runs::analyses(pool, id)
        .await?
        .into_iter()
        .map(|(analysis, adjustment, kind, status)| {
            json!({ "analysis_id": analysis, "adjustment_id": adjustment, "kind": kind, "status": status })
        })
        .collect();
    let before = match row.holdout_spent {
        true => Some(runs::family_trials_before(pool, &row).await?),
        false => None,
    };
    let spec = &version.spec.0;
    let shared_by = (read_as == ReadAs::Grantee).then_some(&row.owner_username);
    Ok(Json(json!({
        "id": row.id,
        "name": row.name,
        "strategy": strategy_view(&row),
        "date_from": row.date_from.to_string(),
        "date_to": row.date_to.to_string(),
        "data_mode": row.data_mode,
        "bar_timeframe": row.bar_timeframe,
        "fill_model": row.fill_model,
        "fill_delay_seconds": fill_delay_of(&row),
        "capital_paise": row.capital_paise,
        "benchmark_sharpe": row.benchmark_sharpe,
        "brokerage_plan_id": row.brokerage_plan_id,
        "include_untrusted_days": row.include_untrusted_days,
        "special_sessions": row.special_sessions,
        "candles": row.candles.as_ref().map(|candles| &candles.0),
        "holdout_spent": row.holdout_spent,
        "family_trials_before": before,
        "sweep_id": row.sweep_id,
        "base_view": { "filters": spec["filters"], "slippage": spec["slippage"] },
        "status": row.status,
        "job": job.as_ref().map(|job| jobs::view(job, &hold)),
        "current_adjustment_id": row.current_adjustment_id,
        "metrics": row.metrics.as_ref().map(|metrics| &metrics.0),
        "days_done": row.days_done,
        "days_total": row.days_total,
        "cost_rows_unverified": row.cost_rows_unverified,
        "rate_table_as_of_ts": row.rate_table_as_of.map(unix_ms),
        "analyses": analyses,
        "owner": { "username": row.owner_username },
        "shared_by": shared_by,
        "error": row.error,
        "created_ts": unix_ms(row.created_at),
        "started_ts": row.started_at.map(unix_ms),
        "finished_ts": row.finished_at.map(unix_ms),
    })))
}

pub async fn cancel(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let mut transaction = state.pool()?.begin().await?;
    let now = state.clock.now();
    let cancelled = runs::cancel(&mut transaction, signed.user.id, id, now).await?;
    transaction.commit().await?;
    match cancelled {
        Cancelled::Cancelled | Cancelled::Asked => {
            let at_once = cancelled == Cancelled::Cancelled;
            let body = json!({ "run_id": id, "cancelled": at_once });
            Ok((StatusCode::ACCEPTED, Json(body)))
        }
        Cancelled::Finished => Err(ApiError::conflict("the run has already finished")),
        Cancelled::NotFound => Err(ApiError::not_found()),
    }
}
