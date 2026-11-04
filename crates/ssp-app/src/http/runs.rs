use crate::admin::rates::date_of;
use crate::admin::users::page_request;
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::SignedIn;
use crate::db::admin_rows;
use crate::db::caller::{self, Caller, ReadAs};
use crate::db::page::{Page, PageQuery};
use crate::db::runs::{self, Cancelled, NewRun, RunRow};
use crate::db::strategies;
use crate::http::AppState;
use crate::http::error::{ApiError, Detail};
use crate::http::extract::{Body, Ids, Params};
use crate::http::jobs;
use crate::http::strategies::NAME_CHARS;
use crate::jobs::builder::DTE_FILTER_NOT_APPLIED;
use crate::jobs::hold;
use crate::jobs::queue::{self, Kind};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::backtest::Accepted;
use ssp_core::catalogue::build::Query;
use ssp_core::spec::document::Document;
use ssp_core::spec::issue::Issue;
use ssp_core::spec::series::{BarTimeframe, DataMode, check_run};
use ssp_core::spec::underlying::{check_underlying, listed, reasons};
use ssp_core::spec::validate::{dte_has_no_expiry, validate};
use time::Date;
use uuid::Uuid;

pub const FILL_MODELS: [&str; 4] = ["next_touch", "same_touch", "ltp", "next_bar_open"];
const NEXT_BAR_OPEN: &str = "next_bar_open";
const NO_EXPIRY: &str = "W_DTE_NO_EXPIRY";

#[derive(Debug, Deserialize)]
pub struct NewRunBody {
    pub strategy_id: Uuid,
    pub strategy_version: i32,
    pub name: String,
    pub date_from: String,
    pub date_to: String,
    pub data_mode: String,
    pub bar_timeframe: Option<String>,
    pub fill_model: String,
    pub capital_paise: Option<i64>,
    pub brokerage_plan_id: Option<i64>,
    pub include_untrusted_days: Option<bool>,
    #[serde(default)]
    pub accepted_warnings: Vec<String>,
}

#[derive(Debug, Default, Deserialize)]
pub struct ListQuery {
    pub strategy_id: Option<Uuid>,
    pub status: Option<String>,
    pub owner_id: Option<Uuid>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

struct Asked {
    from: Date,
    to: Date,
    mode: DataMode,
    timeframe: Option<BarTimeframe>,
}

async fn checked_fields(state: &AppState, body: &NewRunBody) -> Result<Asked, ApiError> {
    let mut problems: Vec<Detail> = Vec::new();
    let name = body.name.trim();
    if name.is_empty() || name.chars().count() > NAME_CHARS {
        problems.push(detail("name", "1 to 200 characters"));
    }
    let from = date_of("date_from", &body.date_from, &mut problems);
    let to = date_of("date_to", &body.date_to, &mut problems);
    if let (Some(from), Some(to)) = (from, to)
        && from > to
    {
        problems.push(detail("date_from", "after date_to"));
    }
    let mode = DataMode::from_name(&body.data_mode);
    if mode.is_none() {
        problems.push(detail("data_mode", "per_second, ohlc or hybrid"));
    }
    let timeframe = match body.bar_timeframe.as_deref() {
        None => Some(None),
        Some(text) => BarTimeframe::from_name(text).map(Some),
    };
    if timeframe.is_none() {
        problems.push(detail(
            "bar_timeframe",
            "1m, 3m, 5m, 10m, 15m, 30m, 60m or 1d",
        ));
    }
    if !FILL_MODELS.contains(&body.fill_model.as_str()) {
        problems.push(detail(
            "fill_model",
            "next_touch, same_touch, ltp or next_bar_open",
        ));
    } else if body.fill_model == NEXT_BAR_OPEN && mode == Some(DataMode::PerSecond) {
        problems.push(detail(
            "fill_model",
            "next_bar_open fills at a bar's open, which a per_second run has not",
        ));
    }
    if body.capital_paise.is_some_and(|capital| capital <= 0) {
        problems.push(detail(
            "capital_paise",
            "a positive number of paise, or null",
        ));
    }
    if let Some(plan) = body.brokerage_plan_id
        && !admin_rows::plan_exists(state.pool()?, plan).await?
    {
        problems.push(detail("brokerage_plan_id", "no such brokerage plan"));
    }
    match (from, to, mode, timeframe) {
        (Some(from), Some(to), Some(mode), Some(timeframe)) if problems.is_empty() => Ok(Asked {
            from,
            to,
            mode,
            timeframe,
        }),
        _ => Err(ApiError::validation("the run is refused", problems)),
    }
}

fn document_of(spec: &Value) -> Result<Document, ApiError> {
    validate(&spec.to_string())
        .document
        .ok_or_else(|| ApiError::internal("a saved strategy version no longer validates"))
}

fn issues_of(issues: &[Issue]) -> Vec<Value> {
    issues
        .iter()
        .filter(|issue| !issue.is_warning())
        .map(|issue| json!({ "path": issue.path, "problem": issue.code, "message": issue.message }))
        .collect()
}

fn backed(state: &AppState, document: &Document, query: &Query) -> Result<(), ApiError> {
    let catalogue = state.catalogues.answer(query).ok_or_else(|| {
        ApiError::unconfigured("the catalogue is not built: SSP_ARCHIVE_DIR is unset or unread")
    })?;
    let Some(entry) = listed(document, &catalogue) else {
        let details = issues_of(&check_underlying(document, &catalogue));
        return Err(ApiError::cannot_run(
            "the strategy cannot run as asked",
            details,
        ));
    };
    let held = reasons(document, entry);
    if held.is_empty() {
        return Ok(());
    }
    let details = held
        .iter()
        .map(|reason| serde_json::to_value(reason).map_err(ApiError::internal))
        .collect::<Result<Vec<_>, _>>()?;
    let message = format!(
        "the catalogue cannot back {} over the range asked",
        entry.name
    );
    Err(ApiError::not_backtestable(message, details))
}

fn accepted_in(warnings: &[String]) -> Result<Accepted, ApiError> {
    if let Some(unknown) = warnings.iter().find(|code| *code != NO_EXPIRY) {
        let problem = format!("{unknown} is not a warning a run can accept");
        let refused = vec![detail("accepted_warnings", &problem)];
        return Err(ApiError::validation("the run is refused", refused));
    }
    Ok(Accepted {
        dte_filter_not_applied: !warnings.is_empty(),
    })
}

fn no_expiry() -> ApiError {
    let message = "an equity has no expiry, so the dte filter cannot apply";
    let issue = json!({ "path": "/filters/dte", "problem": NO_EXPIRY, "message": message });
    ApiError::cannot_run("continue without the filter, or stop", vec![issue])
}

pub async fn create(
    State(state): State<AppState>,
    signed: SignedIn,
    Body(body): Body<NewRunBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let asked = checked_fields(&state, &body).await?;
    let pool = state.pool()?;
    let caller = Caller::of(&signed);
    if !caller::owns_strategy(pool, &caller, body.strategy_id).await? {
        return Err(ApiError::not_found());
    }
    let version = strategies::version(pool, body.strategy_id, body.strategy_version)
        .await?
        .ok_or_else(ApiError::not_found)?;
    let document = document_of(&version.spec.0)?;
    let accepted = accepted_in(&body.accepted_warnings)?;
    let not_applied = dte_has_no_expiry(&document);
    if not_applied && !accepted.dte_filter_not_applied {
        return Err(no_expiry());
    }
    let issues = issues_of(&check_run(&document, asked.mode, asked.timeframe));
    if !issues.is_empty() {
        return Err(ApiError::cannot_run(
            "the strategy cannot run as asked",
            issues,
        ));
    }
    if asked.mode != DataMode::PerSecond {
        return Err(ApiError::unconfigured(format!(
            "an {} run needs broker candles, which tickvault does not write yet (BAR-4)",
            asked.mode.name()
        )));
    }
    if let Some((from, to)) =
        runs::holdout_touching(pool, body.strategy_id, asked.from, asked.to).await?
    {
        return Err(ApiError::holdout_locked(from, to));
    }
    let include_untrusted_days = body.include_untrusted_days.unwrap_or(false);
    let query = Query {
        from: Some(asked.from),
        to: Some(asked.to),
        include_untrusted_days,
    };
    backed(&state, &document, &query)?;
    let run = NewRun {
        owner: caller.id,
        strategy_id: body.strategy_id,
        strategy_version: body.strategy_version,
        name: body.name.trim(),
        date_from: asked.from,
        date_to: asked.to,
        data_mode: asked.mode.name(),
        bar_timeframe: asked.timeframe.map(BarTimeframe::name),
        fill_model: &body.fill_model,
        capital_paise: body.capital_paise,
        brokerage_plan_id: body.brokerage_plan_id,
        include_untrusted_days,
    };
    let mut transaction = pool.begin().await?;
    let now = crate::http::limits::admission::admit(&mut transaction, &state, &signed).await?;
    let run_id = runs::insert(&mut transaction, &run, now).await?;
    let mut target = json!({ "run_id": run_id });
    if not_applied {
        target[DTE_FILTER_NOT_APPLIED] = json!(true);
    }
    let owner = Some(caller.id);
    let job = queue::enqueue(&mut transaction, owner, Kind::BuilderRun, &target, now).await?;
    let position = queue::ahead_of(&mut transaction, job.id).await?;
    transaction.commit().await?;
    let hold = hold::current(pool, now).await.map_err(ApiError::internal)?;
    let starts_after = hold.held_until.filter(|_| hold.holds_work()).map(unix_ms);
    Ok((
        StatusCode::ACCEPTED,
        Json(json!({
            "run_id": run_id,
            "job_id": job.id,
            "position_in_queue": position,
            "starts_after_ts": starts_after,
        })),
    ))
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
    let status = query.status.as_deref();
    let request = page_request(&page)?;
    let rows = runs::list(state.pool()?, owner, query.strategy_id, status, &request).await?;
    Ok(Json(rows.map(|row| summary(&row))))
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
        "capital_paise": row.capital_paise,
        "brokerage_plan_id": row.brokerage_plan_id,
        "include_untrusted_days": row.include_untrusted_days,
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
