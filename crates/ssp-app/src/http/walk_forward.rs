use crate::auth::login::{detail, unix_ms};
use crate::auth::session::SignedIn;
use crate::db::caller::Caller;
use crate::db::runs::NewRun;
use crate::db::sweeps::{self, NewSweep, NewTrial};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Body;
use crate::http::limits::admission::admit;
use crate::http::run_ohlc::{Purpose, candle_trading_days};
use crate::http::run_setup::{new_run, prepared_for, still_clear};
use crate::http::sweeps::{
    SweepBody, checked_body, chosen_view, most_trials, parameters_view, planned, run_fields_of,
    target_of,
};
use crate::jobs::hold;
use crate::jobs::queue::{self, Kind};
use crate::jobs::sweep::WALK_FORWARD;
use crate::jobs::walk_forward::EMBARGO_SESSIONS;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use ssp_core::archive::layout::list_chain_days;
use ssp_core::backtest::trials::trial_document;
use ssp_core::spec::document::Document;
use ssp_core::spec::series::DataMode;
use ssp_core::spec::values::ParamValues;
use ssp_core::sweep::purge::longest_possible;
use ssp_core::sweep::walk_forward::{WalkForwardPlan, Window, windows};
use ssp_core::validation::cscv::MOST_GROUPS;
use std::collections::BTreeSet;
use time::Date;
use uuid::Uuid;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Split {
    pub in_sample_days: usize,
    pub out_of_sample_days: usize,
    pub anchored: bool,
    pub step_days: usize,
}

fn refused(path: &str, problem: &str) -> ApiError {
    ApiError::validation("the walk-forward is refused", vec![detail(path, problem)])
}

fn split_of(body: &mut SweepBody) -> Result<Split, ApiError> {
    let split = body.unknown.remove("split");
    let split = split.ok_or_else(|| refused("split", "a walk-forward names its windows"))?;
    serde_json::from_value(split).map_err(|error| refused("split", &error.to_string()))
}

fn groups_of(asked: Option<Value>, days: usize) -> Result<Option<u64>, ApiError> {
    let Some(groups) = asked else {
        return Ok(None);
    };
    let groups = groups
        .as_u64()
        .filter(|groups| groups % 2 == 0 && *groups >= 2);
    let groups = groups.filter(|groups| *groups as usize <= days.min(MOST_GROUPS));
    let problem = format!("an even number no larger than the days or {MOST_GROUPS}");
    groups
        .map(Some)
        .ok_or_else(|| refused("cpcv_groups", &problem))
}

async fn trading_days(state: &AppState, (from, to): (Date, Date)) -> Result<Vec<Date>, ApiError> {
    let sources = state.sources.clone();
    let sources = sources.ok_or_else(|| ApiError::unconfigured("the archive is not configured"))?;
    let listing = tokio::task::spawn_blocking(move || list_chain_days(&sources.archive, None))
        .await
        .map_err(ApiError::internal)?
        .map_err(ApiError::internal)?;
    let dates = listing.days.iter().map(|day| day.date);
    let kept: BTreeSet<Date> = dates.filter(|date| (from..=to).contains(date)).collect();
    Ok(kept.into_iter().collect())
}

fn embargo_of(document: &Document, picks: &[ParamValues]) -> Result<usize, ApiError> {
    let mut longest = 0;
    for pick in picks {
        let trial = trial_document(document, pick)
            .map_err(|error| refused("parameters", &error.to_string()))?;
        let held = longest_possible(&trial)
            .ok_or_else(|| refused("parameters", "a trial's exit_dte is above its entry_dte"))?;
        longest = longest.max(held);
    }
    Ok(longest)
}

fn windows_of(split: &Split, embargo: usize, days: usize) -> Result<Vec<Window>, ApiError> {
    let plan = WalkForwardPlan {
        in_sample: split.in_sample_days,
        out_of_sample: split.out_of_sample_days,
        step: split.step_days,
        anchored: split.anchored,
        embargo,
    };
    windows(days, plan).map_err(|error| {
        let issue = json!({"path": "/split", "problem": "E_SWEEP", "message": error.to_string()});
        ApiError::cannot_run("the range cannot be split as asked", vec![issue])
    })
}

fn trials_of(
    picks: &[ParamValues],
    window: usize,
    first: usize,
) -> Result<(Vec<NewTrial>, NewTrial), ApiError> {
    let at = window as i32;
    let mut trained = Vec::with_capacity(picks.len());
    for (offset, pick) in picks.iter().enumerate() {
        trained.push(NewTrial {
            index: (first + offset) as i32,
            parameters: chosen_view(pick)?,
            is_oos: Some(false),
            window: Some(at),
        });
    }
    let tested = NewTrial {
        index: (first + picks.len()) as i32,
        parameters: json!({}),
        is_oos: Some(true),
        window: Some(at),
    };
    Ok((trained, tested))
}

fn ranged<'a>(run: &NewRun<'a>, days: &[Date], range: &std::ops::Range<usize>) -> NewRun<'a> {
    NewRun {
        date_from: days[range.start],
        date_to: days[range.end - 1],
        ..run.clone()
    }
}

pub async fn create(
    State(state): State<AppState>,
    signed: SignedIn,
    Body(mut body): Body<SweepBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let split = split_of(&mut body)?;
    let caller = Caller::of(&signed);
    let groups = body.unknown.remove("cpcv_groups");
    checked_body(&body)?;
    let prepared = prepared_for(&state, &caller, &body.run, Purpose::WalkForward).await?;
    let range = (prepared.asked.from, prepared.asked.to);
    let bar = prepared.asked.timeframe;
    let days = match prepared.asked.mode {
        DataMode::Ohlc => candle_trading_days(&state, &prepared.document, bar, range).await?,
        DataMode::PerSecond => trading_days(&state, range).await?,
        DataMode::Hybrid => {
            let mut either: BTreeSet<Date> =
                trading_days(&state, range).await?.into_iter().collect();
            either.extend(candle_trading_days(&state, &prepared.document, bar, range).await?);
            either.into_iter().collect()
        }
    };
    let groups = groups_of(groups, days.len())?;
    let id = Uuid::now_v7();
    let plan = planned(&state, &body, &prepared, id).await?;
    let embargo = embargo_of(&prepared.document, &plan.picks)?;
    let windows = windows_of(&split, embargo, days.len())?;
    let total = windows.len() * (plan.picks.len() + 1);
    let most = most_trials(&state).await?;
    if total > most {
        return Err(ApiError::too_large(format!(
            "the walk-forward has {total} trials; max_trials_per_sweep is {most}"
        )));
    }
    let parameters = parameters_view(&plan.declared)?;
    let run_fields = run_fields_of(&body.run, &prepared);
    let seed = plan.seed.map(|seed| seed.to_string());
    let mut kept = serde_json::to_value(&split).map_err(ApiError::internal)?;
    kept["cpcv_groups"] = json!(groups);
    kept[EMBARGO_SESSIONS] = json!(embargo);
    let sweep = NewSweep {
        id,
        kind: WALK_FORWARD,
        search: &body.kind,
        parameters: &parameters,
        samples: plan.samples.map(|samples| samples as i32),
        seed: seed.as_deref(),
        split: Some(&kept),
        objective: &body.objective,
        run_fields: &run_fields,
        trials_total: total as i32,
    };
    let run = new_run(&body.run, &prepared, caller.id);
    let pool = state.pool()?;
    let mut transaction = pool.begin().await?;
    let now = admit(&mut transaction, &state, &signed).await?;
    still_clear(&mut transaction, &run, None).await?;
    sweeps::insert(&mut transaction, &sweep, &run, now).await?;
    let per_window = plan.picks.len() + 1;
    for (at, window) in windows.iter().enumerate() {
        let (trained, tested) = trials_of(&plan.picks, at, at * per_window)?;
        let in_sample = ranged(&run, &days, &window.in_sample);
        sweeps::insert_trials(&mut transaction, id, &in_sample, &trained, now).await?;
        let out_of_sample = ranged(&run, &days, &window.out_of_sample);
        sweeps::insert_trials(&mut transaction, id, &out_of_sample, &[tested], now).await?;
    }
    let target = target_of(id, &prepared);
    let owner = Some(caller.id);
    let job = queue::enqueue(&mut transaction, owner, Kind::WalkForward, &target, now).await?;
    transaction.commit().await?;
    let hold = hold::current(pool, now).await.map_err(ApiError::internal)?;
    let starts = hold.starts_after().map(unix_ms);
    let answer = json!({
        "sweep_id": id,
        "trials_total": total,
        "job_id": job.id,
        "starts_after_ts": starts,
    });
    Ok((StatusCode::ACCEPTED, Json(answer)))
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/walk_forward.rs"]
mod tests;
