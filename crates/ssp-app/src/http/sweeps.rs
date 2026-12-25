use crate::admin::users::ordered_request;
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::SignedIn;
use crate::db::caller::{self, Caller};
use crate::db::page::{Order, Page, PageQuery};
use crate::db::runs::Cancelled;
use crate::db::settings;
use crate::db::sweep_best;
use crate::db::sweeps::{self, NewSweep, NewTrial, SweepRow, TrialRow};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids, Params};
use crate::http::limits::admission::admit;
use crate::http::run_ohlc::Purpose;
use crate::http::run_setup::{NewRunBody, Prepared, new_run, prepared_for, still_clear};
use crate::jobs::builder::DTE_FILTER_NOT_APPLIED;
use crate::jobs::hold;
use crate::jobs::queue::{self, Kind};
use crate::jobs::sweep::sweep_folder;
use crate::jobs::sweep_plan::{GRID, RANDOM, Search, combinations, declared_values, derived_seed};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Map, Value, json};
use ssp_core::metrics::objective::direction_of;
use ssp_core::results::json::read_json;
use ssp_core::spec::values::{ParamValue, ParamValues};
use ssp_core::sweep::error::SweepError;
use ssp_core::sweep::grid::Declared;
use ssp_core::validation::report::VALIDATION_FILE;
use std::collections::{BTreeMap, HashMap};
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct SweepBody {
    #[serde(flatten)]
    pub run: NewRunBody,
    pub kind: String,
    pub samples: Option<u64>,
    pub seed: Option<String>,
    pub objective: String,
    #[serde(flatten)]
    pub unknown: BTreeMap<String, Value>,
}

#[derive(Debug, Default, Deserialize)]
pub struct SweepsQuery {
    pub strategy_id: Option<Uuid>,
    pub order: Option<Order>,
    pub limit: Option<i64>,
    pub cursor: Option<String>,
}

fn refused(path: &str, problem: &str) -> ApiError {
    ApiError::validation("the sweep is refused", vec![detail(path, problem)])
}

fn seed_of(body: &SweepBody, id: Uuid) -> Result<Option<u64>, ApiError> {
    if body.kind != RANDOM {
        return match body.seed {
            Some(_) => Err(refused("seed", "only a random sweep draws from a seed")),
            None => Ok(None),
        };
    }
    match &body.seed {
        None => Ok(Some(derived_seed(id))),
        Some(text) => text
            .parse()
            .map(Some)
            .map_err(|_| refused("seed", "a decimal unsigned 64-bit integer")),
    }
}

fn samples_of(body: &SweepBody) -> Result<Option<usize>, ApiError> {
    match (body.kind.as_str(), body.samples) {
        (RANDOM, Some(samples)) => Ok(Some(samples as usize)),
        (RANDOM, None) => Err(refused(
            "samples",
            "a random sweep draws a number of samples",
        )),
        (_, Some(_)) => Err(refused("samples", "only a random sweep draws samples")),
        (_, None) => Ok(None),
    }
}

pub(crate) fn checked_body(body: &SweepBody) -> Result<(), ApiError> {
    if let Some(name) = body.unknown.keys().next() {
        return Err(ApiError::bad_request(format!(
            "a sweep takes no field {name}: it varies only the strategy's declared parameters"
        )));
    }
    if ![GRID, RANDOM].contains(&body.kind.as_str()) {
        return Err(refused("kind", "grid or random"));
    }
    if direction_of(&body.objective).is_none() {
        return Err(refused("objective", "a metric a sweep may optimise"));
    }
    Ok(())
}

fn sweep_error(error: &SweepError) -> ApiError {
    if matches!(error, SweepError::TooMany { .. }) {
        return ApiError::too_large(format!("the sweep has too many trials: {error}"));
    }
    let issue = json!({"path": "/parameters", "problem": "E_SWEEP", "message": error.to_string()});
    ApiError::cannot_run("the strategy cannot be swept as asked", vec![issue])
}

pub(crate) async fn most_trials(state: &AppState) -> Result<usize, ApiError> {
    let rows = settings::snapshot(state.pool()?).await?;
    let row = rows.iter().find(|row| row.key == settings::MAX_TRIALS);
    let most = row.and_then(|row| row.value.0.as_u64());
    let most = most.filter(|most| *most >= 1);
    let most = most.ok_or_else(|| ApiError::unconfigured("max_trials_per_sweep is not set"))?;
    Ok(most as usize)
}

pub(crate) fn parameters_view(declared: &[Declared<ParamValue>]) -> Result<Value, ApiError> {
    let mut named = Map::new();
    for one in declared {
        let values = serde_json::to_value(&one.values).map_err(ApiError::internal)?;
        named.insert(one.name.clone(), values);
    }
    Ok(Value::Object(named))
}

pub(crate) fn chosen_view(values: &ParamValues) -> Result<Value, ApiError> {
    serde_json::to_value(values).map_err(ApiError::internal)
}

pub(crate) fn run_fields_of(body: &NewRunBody, prepared: &Prepared) -> Value {
    let asked = &prepared.asked;
    json!({
        "name": body.name.trim(),
        "date_from": asked.from.to_string(),
        "date_to": asked.to.to_string(),
        "data_mode": asked.mode.name(),
        "bar_timeframe": body.bar_timeframe,
        "fill_model": asked.fill.model,
        "fill_delay_seconds": asked.fill.delay_seconds,
        "capital_paise": body.capital_paise,
        "brokerage_plan_id": body.brokerage_plan_id,
        "include_untrusted_days": prepared.include_untrusted_days,
        "candles": asked.candles.map(|candles| candles.stored()),
    })
}

pub(crate) struct Planned {
    pub(crate) declared: Vec<Declared<ParamValue>>,
    pub(crate) picks: Vec<ParamValues>,
    pub(crate) samples: Option<usize>,
    pub(crate) seed: Option<u64>,
}

pub(crate) async fn planned(
    state: &AppState,
    body: &SweepBody,
    prepared: &Prepared,
    id: Uuid,
) -> Result<Planned, ApiError> {
    let most = most_trials(state).await?;
    let samples = samples_of(body)?;
    let seed = seed_of(body, id)?;
    let declared = declared_values(&prepared.document, &prepared.spec, most)
        .map_err(|error| sweep_error(&error))?;
    if declared.is_empty() {
        return Err(sweep_error(&SweepError::NoParameters));
    }
    let search = Search {
        search: &body.kind,
        samples,
        seed,
        most,
    };
    let picks = combinations(&declared, search).map_err(|error| sweep_error(&error))?;
    Ok(Planned {
        declared,
        picks,
        samples,
        seed,
    })
}

pub(crate) fn target_of(id: Uuid, prepared: &Prepared) -> Value {
    let mut target = json!({ "sweep_id": id });
    if prepared.not_applied {
        target[DTE_FILTER_NOT_APPLIED] = json!(true);
    }
    target
}

pub async fn create(
    State(state): State<AppState>,
    signed: SignedIn,
    Body(body): Body<SweepBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    checked_body(&body)?;
    let caller = Caller::of(&signed);
    let prepared = prepared_for(&state, &caller, &body.run, Purpose::Sweep).await?;
    let id = Uuid::now_v7();
    let plan = planned(&state, &body, &prepared, id).await?;
    let mut trials = Vec::with_capacity(plan.picks.len());
    for (index, pick) in plan.picks.iter().enumerate() {
        trials.push(NewTrial {
            index: index as i32,
            parameters: chosen_view(pick)?,
            is_oos: None,
            window: None,
        });
    }
    let parameters = parameters_view(&plan.declared)?;
    let run_fields = run_fields_of(&body.run, &prepared);
    let seed = plan.seed.map(|seed| seed.to_string());
    let sweep = NewSweep {
        id,
        kind: &body.kind,
        search: &body.kind,
        parameters: &parameters,
        samples: plan.samples.map(|samples| samples as i32),
        seed: seed.as_deref(),
        split: None,
        objective: &body.objective,
        run_fields: &run_fields,
        trials_total: trials.len() as i32,
    };
    let run = new_run(&body.run, &prepared, caller.id);
    let pool = state.pool()?;
    let mut transaction = pool.begin().await?;
    let now = admit(&mut transaction, &state, &signed).await?;
    still_clear(&mut transaction, &run, None).await?;
    sweeps::insert(&mut transaction, &sweep, &run, now).await?;
    sweeps::insert_trials(&mut transaction, id, &run, &trials, now).await?;
    let target = target_of(id, &prepared);
    let owner = Some(caller.id);
    let job = queue::enqueue(&mut transaction, owner, Kind::Sweep, &target, now).await?;
    transaction.commit().await?;
    let hold = hold::current(pool, now).await.map_err(ApiError::internal)?;
    let starts = hold.starts_after().map(unix_ms);
    let answer = json!({
        "sweep_id": id,
        "trials_total": trials.len(),
        "job_id": job.id,
        "starts_after_ts": starts,
    });
    Ok((StatusCode::ACCEPTED, Json(answer)))
}

pub(crate) fn trial_view(row: &TrialRow) -> Value {
    json!({
        "trial_index": row.trial_index,
        "trades_counted": row.unit(),
        "parameters": row.parameters.as_ref().map(|parameters| &parameters.0),
        "metrics": row.metrics.as_ref().map(|metrics| &metrics.0),
        "run_id": row.id,
        "is_oos": row.is_oos,
        "window": row.window_index,
        "status": row.status,
    })
}

fn view(row: &SweepRow, best: Option<&TrialRow>) -> Value {
    json!({
        "id": row.id,
        "owner": { "username": row.owner_username },
        "kind": row.kind,
        "search": row.search,
        "status": row.status,
        "objective": row.objective,
        "strategy": {
            "id": row.strategy_id, "name": row.strategy_name, "version": row.strategy_version,
        },
        "parameters": row.parameters.0,
        "samples": row.samples,
        "seed": row.seed,
        "split": row.split.as_ref().map(|split| &split.0),
        "run_fields": row.run_fields.0,
        "special_sessions": row.special_sessions,
        "trials_total": row.trials_total,
        "trials_done": row.trials_done,
        "lifetime_trials": row.lifetime_trials,
        "best_trial": best.map(trial_view),
        "analysis_id": row.analysis_id,
        "created_ts": unix_ms(row.created_at),
        "finished_ts": row.finished_at.map(unix_ms),
    })
}

pub(crate) async fn best_of(
    state: &AppState,
    row: &SweepRow,
) -> Result<Option<TrialRow>, ApiError> {
    let found = sweep_best::best_trial(state.pool()?, row.id, &row.objective).await?;
    Ok(found)
}

pub async fn list(
    State(state): State<AppState>,
    signed: SignedIn,
    Params(query): Params<SweepsQuery>,
) -> Result<Json<Page<Value>>, ApiError> {
    let page = PageQuery {
        limit: query.limit,
        cursor: query.cursor,
    };
    let order = query.order.unwrap_or_default();
    let request = ordered_request(page, order)?;
    let owner = signed.user.id;
    let rows = sweeps::list(state.pool()?, owner, query.strategy_id, order, &request).await?;
    let asked: Vec<(Uuid, String)> = rows
        .items
        .iter()
        .map(|row| (row.id, row.objective.clone()))
        .collect();
    let found = sweep_best::best_trials(state.pool()?, &asked).await?;
    let best: HashMap<Uuid, TrialRow> = found.into_iter().collect();
    let show = |row: &SweepRow| view(row, best.get(&row.id));
    let items: Vec<Value> = rows.items.iter().map(show).collect();
    Ok(Json(Page {
        items,
        next_cursor: rows.next_cursor,
        total: rows.total,
    }))
}

pub(crate) async fn readable(
    state: &AppState,
    signed: &SignedIn,
    id: Uuid,
) -> Result<SweepRow, ApiError> {
    let pool = state.pool()?;
    let caller = Caller::of(signed);
    caller::sweep(pool, &caller, id, state.clock.now())
        .await?
        .ok_or_else(ApiError::not_found)?;
    let row = sweeps::by_id(pool, id).await?;
    row.ok_or_else(ApiError::not_found)
}

fn validation_of(state: &AppState, row: &SweepRow) -> Result<Value, ApiError> {
    let Some(data) = &state.app_data else {
        return Ok(Value::Null);
    };
    let path = sweep_folder(data, row.owner_id, row.id).join(VALIDATION_FILE);
    if !path.is_file() {
        return Ok(Value::Null);
    }
    read_json(&path).map_err(ApiError::internal)
}

pub async fn read(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let row = readable(&state, &signed, id).await?;
    let best = best_of(&state, &row).await?;
    let mut answer = view(&row, best.as_ref());
    answer["validation"] = validation_of(&state, &row)?;
    Ok(Json(answer))
}

pub async fn cancel(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let mut transaction = state.pool()?.begin().await?;
    let now = state.clock.now();
    let cancelled = sweeps::cancel(&mut transaction, signed.user.id, id, now).await?;
    transaction.commit().await?;
    match cancelled {
        Cancelled::Cancelled | Cancelled::Asked => {
            let at_once = cancelled == Cancelled::Cancelled;
            let body = json!({ "sweep_id": id, "cancelled": at_once });
            Ok((StatusCode::ACCEPTED, Json(body)))
        }
        Cancelled::Finished => Err(ApiError::conflict("the sweep has already finished")),
        Cancelled::NotFound => Err(ApiError::not_found()),
    }
}
