use crate::admin::rates::date_of;
use crate::auth::login::detail;
use crate::db::admin_rows;
use crate::db::caller::{self, Caller};
use crate::db::runs::{self, NewRun};
use crate::db::strategies;
use crate::http::AppState;
use crate::http::error::{ApiError, Detail};
use crate::http::strategies::NAME_CHARS;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::PgConnection;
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
    #[serde(default)]
    pub benchmark_sharpe: Option<f64>,
    pub brokerage_plan_id: Option<i64>,
    pub include_untrusted_days: Option<bool>,
    #[serde(default)]
    pub accepted_warnings: Vec<String>,
}

pub(crate) struct Asked {
    pub(crate) from: Date,
    pub(crate) to: Date,
    pub(crate) mode: DataMode,
    pub(crate) timeframe: Option<BarTimeframe>,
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

pub(crate) struct Prepared {
    pub(crate) asked: Asked,
    pub(crate) document: Document,
    pub(crate) spec: Value,
    pub(crate) not_applied: bool,
    pub(crate) include_untrusted_days: bool,
}

pub(crate) async fn prepared(
    state: &AppState,
    caller: &Caller,
    body: &NewRunBody,
) -> Result<Prepared, ApiError> {
    prepared_for(state, caller, body, None).await
}

pub(crate) async fn prepared_for(
    state: &AppState,
    caller: &Caller,
    body: &NewRunBody,
    spending: Option<Uuid>,
) -> Result<Prepared, ApiError> {
    let asked = checked_fields(state, body).await?;
    let pool = state.pool()?;
    if !caller::owns_strategy(pool, caller, body.strategy_id).await? {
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
        runs::holdout_touching(pool, body.strategy_id, asked.from, asked.to, spending).await?
    {
        return Err(ApiError::holdout_locked(from, to));
    }
    let include_untrusted_days = body.include_untrusted_days.unwrap_or(false);
    let query = Query {
        from: Some(asked.from),
        to: Some(asked.to),
        include_untrusted_days,
    };
    backed(state, &document, &query)?;
    Ok(Prepared {
        asked,
        document,
        spec: version.spec.0,
        not_applied,
        include_untrusted_days,
    })
}

pub(crate) async fn still_clear(
    connection: &mut PgConnection,
    run: &NewRun<'_>,
) -> Result<(), ApiError> {
    let (from, to) = (run.date_from, run.date_to);
    let locked = runs::holdout_touching(connection, run.strategy_id, from, to, None).await?;
    match locked {
        Some((from, to)) => Err(ApiError::holdout_locked(from, to)),
        None => Ok(()),
    }
}

pub(crate) fn new_run<'a>(body: &'a NewRunBody, prepared: &'a Prepared, owner: Uuid) -> NewRun<'a> {
    let asked = &prepared.asked;
    NewRun {
        owner,
        strategy_id: body.strategy_id,
        strategy_version: body.strategy_version,
        name: body.name.trim(),
        date_from: asked.from,
        date_to: asked.to,
        data_mode: asked.mode.name(),
        bar_timeframe: asked.timeframe.map(BarTimeframe::name),
        fill_model: &body.fill_model,
        capital_paise: body.capital_paise,
        benchmark_sharpe: body.benchmark_sharpe,
        brokerage_plan_id: body.brokerage_plan_id,
        include_untrusted_days: prepared.include_untrusted_days,
        holdout_spent: false,
    }
}
