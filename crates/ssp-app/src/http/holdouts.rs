use crate::admin::rates::date_of;
use crate::auth::login::{detail, unix_ms};
use crate::auth::session::SignedIn;
use crate::db::caller::{self, Caller};
use crate::db::holdouts::{self, HoldoutRow, Locking, SpentDates};
use crate::db::runs::{self, NewRun};
use crate::db::settings;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Body, Ids};
use crate::http::limits::admission::admit;
use crate::http::run_ohlc::Purpose;
use crate::http::run_setup::{NewRunBody, new_run, prepared_for, still_clear, still_there};
use crate::jobs::builder::DTE_FILTER_NOT_APPLIED;
use crate::jobs::queue::{self, Kind};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};
use ssp_core::results::settings::SpecialSessions;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct LockBody {
    pub from_date: String,
    pub to_date: String,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpendBody {
    pub strategy_version: i32,
    pub name: String,
    pub data_mode: String,
    pub bar_timeframe: Option<String>,
    pub fill_model: String,
    #[serde(default)]
    pub fill_delay_seconds: Option<i64>,
    pub capital_paise: Option<i64>,
    pub brokerage_plan_id: Option<i64>,
    pub include_untrusted_days: Option<bool>,
    #[serde(default)]
    pub special_sessions: SpecialSessions,
    #[serde(default)]
    pub accepted_warnings: Vec<String>,
    #[serde(default)]
    pub candles: Option<Value>,
}

fn view(row: &HoldoutRow) -> Value {
    json!({
        "holdout_id": row.id,
        "from_date": row.from_date.to_string(),
        "to_date": row.to_date.to_string(),
        "locked_ts": unix_ms(row.locked_at),
        "spent_ts": row.spent_at.map(unix_ms),
        "spent_run_id": row.spent_run_id,
    })
}

pub async fn lock(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Body(body): Body<LockBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let mut problems = Vec::new();
    let from = date_of("from_date", &body.from_date, &mut problems);
    let to = date_of("to_date", &body.to_date, &mut problems);
    if let (Some(from), Some(to)) = (from, to)
        && from > to
    {
        problems.push(detail("from_date", "after to_date"));
    }
    let (Some(from), Some(to), true) = (from, to, problems.is_empty()) else {
        return Err(ApiError::validation("the hold-out is refused", problems));
    };
    let pool = state.pool()?;
    let caller = Caller::of(&signed);
    if !caller::owns_strategy(pool, &caller, id).await? {
        return Err(ApiError::not_found());
    }
    let mut transaction = pool.begin().await?;
    settings::lock(&mut transaction).await?;
    still_there(&mut transaction, id).await?;
    let now = state.clock.now();
    let row = match holdouts::lock(&mut transaction, caller.id, id, from, to, now).await? {
        Locking::Locked(row) => row,
        Locking::HeldAlready => {
            return Err(ApiError::conflict(
                "this strategy already has a locked hold-out; spend it first",
            ));
        }
        Locking::DatesSpent => {
            drop(transaction);
            let spent = holdouts::spent_touching(pool, id, from, to).await?;
            return Err(dates_spent(&spent));
        }
    };
    if let Some(working) = holdouts::work_touching(&mut transaction, id, from, to).await? {
        let whose = working.copy.map_or_else(
            || "this strategy".to_string(),
            |name| format!("your copy \"{name}\""),
        );
        return Err(ApiError::conflict(format!(
            "a run or sweep of {whose} over these dates has not ended"
        )));
    }
    transaction.commit().await?;
    Ok((StatusCode::CREATED, Json(view(&row))))
}

fn whose(first: &SpentDates, more: &str) -> String {
    let (from, to) = (first.from_date, first.to_date);
    let run = first.run_name.as_ref();
    if first.own {
        let by = run.map_or_else(String::new, |name| format!(", by the run \"{name}\""));
        return format!(
            "this strategy's hold-out from {from} to {to}{by}{more}, which is already spent"
        );
    }
    let spent = format!("a hold-out from {from} to {to}{more}, already spent by");
    let Some(strategy) = first.by_own_strategy.as_ref() else {
        return format!("{spent} a strategy this copy came from");
    };
    let on = run.map_or_else(String::new, |name| format!(", on the run \"{name}\""));
    format!("{spent} your strategy \"{strategy}\", of the same family of copies{on}")
}

fn dates_spent(spent: &[SpentDates]) -> ApiError {
    let more = match spent.len() {
        0 | 1 => String::new(),
        every => format!(" (and {} more)", every - 1),
    };
    let named = spent.first().map_or_else(
        || "a hold-out which is already spent".to_string(),
        |first| whose(first, &more),
    );
    let message = format!(
        "these dates overlap {named}: a hold-out is spent once, so choose dates outside it"
    );
    let details = spent.iter().map(|each| {
        json!({
            "holdout_id": each.id,
            "from_date": each.from_date.to_string(),
            "to_date": each.to_date.to_string(),
            "spent_run_id": each.run_id,
        })
    });
    ApiError::holdout_spent(message, details.collect())
}

pub async fn read(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<Json<Value>, ApiError> {
    let pool = state.pool()?;
    let caller = Caller::of(&signed);
    caller::strategy(pool, &caller, id, state.clock.now())
        .await?
        .ok_or_else(ApiError::not_found)?;
    let row = holdouts::latest_of(pool, id).await?;
    let row = row.ok_or_else(ApiError::not_found)?;
    Ok(Json(view(&row)))
}

fn run_body(body: SpendBody, row: &HoldoutRow) -> NewRunBody {
    NewRunBody {
        strategy_id: row.strategy_id,
        strategy_version: body.strategy_version,
        name: body.name,
        date_from: row.from_date.to_string(),
        date_to: row.to_date.to_string(),
        data_mode: body.data_mode,
        bar_timeframe: body.bar_timeframe,
        fill_model: body.fill_model,
        fill_delay_seconds: body.fill_delay_seconds,
        capital_paise: body.capital_paise,
        benchmark_sharpe: None,
        brokerage_plan_id: body.brokerage_plan_id,
        include_untrusted_days: body.include_untrusted_days,
        special_sessions: body.special_sessions,
        accepted_warnings: body.accepted_warnings,
        candles: body.candles,
    }
}

pub async fn spend(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Body(body): Body<SpendBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let pool = state.pool()?;
    let caller = Caller::of(&signed);
    let row = holdouts::by_id(pool, id).await?;
    let row = row.filter(|row| row.owner_id == caller.id);
    let row = row.ok_or_else(ApiError::not_found)?;
    let spent = || ApiError::conflict("this hold-out is already spent");
    if row.spent_at.is_some() {
        return Err(spent());
    }
    let asked = run_body(body, &row);
    let prepared = prepared_for(&state, &caller, &asked, Purpose::Spend(id)).await?;
    let run = NewRun {
        holdout_spent: true,
        ..new_run(&asked, &prepared, caller.id)
    };
    let mut transaction = pool.begin().await?;
    let now = admit(&mut transaction, &state, &signed).await?;
    still_clear(&mut transaction, &run, Some(id)).await?;
    let run_id = runs::insert(&mut transaction, &run, now).await?;
    if !holdouts::spend(&mut transaction, id, run_id, now).await? {
        return Err(spent());
    }
    let mut target = json!({ "run_id": run_id });
    if prepared.not_applied {
        target[DTE_FILTER_NOT_APPLIED] = json!(true);
    }
    let owner = Some(caller.id);
    let job = queue::enqueue(&mut transaction, owner, Kind::BuilderRun, &target, now).await?;
    transaction.commit().await?;
    let answer = json!({ "run_id": run_id, "job_id": job.id });
    Ok((StatusCode::ACCEPTED, Json(answer)))
}
