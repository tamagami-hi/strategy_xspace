use crate::auth::session::SignedIn;
use crate::db::caller::{self, Caller};
use crate::db::runs::{self, RunRow};
use crate::db::sweeps;
use crate::http::AppState;
use crate::http::analyses::{AnalysisBody, refused};
use crate::http::error::ApiError;
use crate::http::positions::keep_positions;
use crate::http::run_days::keep_session_dte;
use crate::http::view_metrics::{Stored, keep_metrics};
use crate::jobs::builder::run_folder;
use crate::jobs::market_read::{folder_name, reads_market};
use crate::jobs::sweep::sweep_relative;
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use std::path::Path;
use uuid::Uuid;

const DONE: &str = "done";

pub(super) struct Subject {
    pub(super) id: Uuid,
    pub(super) beside: Option<Uuid>,
    pub(super) output_path: String,
}

pub(super) async fn subject_of(
    state: &AppState,
    signed: &SignedIn,
    body: &AnalysisBody,
    analysis: Uuid,
) -> Result<Subject, ApiError> {
    match body.subject_kind.as_str() {
        "sweep" => sweep_subject(state, signed, body).await,
        "compare" => compare_subject(state, signed, body, analysis).await,
        _ => run_subject(state, signed, body).await,
    }
}

async fn finished_run(state: &AppState, caller: &Caller, run: Uuid) -> Result<RunRow, ApiError> {
    let pool = state.pool()?;
    if !caller::owns_run(pool, caller, run).await? {
        return Err(ApiError::not_found());
    }
    let found = runs::by_id(pool, run)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if found.status != DONE {
        let status = &found.status;
        let message = format!("a run is analysed once it is done; it is {status}");
        return Err(ApiError::conflict(message));
    }
    Ok(found)
}

async fn run_subject(
    state: &AppState,
    signed: &SignedIn,
    body: &AnalysisBody,
) -> Result<Subject, ApiError> {
    let [run] = body.subject_ids[..] else {
        return Err(refused("subject_ids", "one run"));
    };
    let pool = state.pool()?;
    let found = finished_run(state, &Caller::of(signed), run).await?;
    let view = match body.adjustment_id {
        None => BASE_VIEW.to_string(),
        Some(adjustment) if runs::has_adjustment(pool, run, adjustment).await? => {
            adjustment.to_string()
        }
        Some(_) => return Err(ApiError::not_found()),
    };
    if let Some(data) = state.app_data.as_ref() {
        let folder = run_folder(data, found.owner_id, run);
        keep_positions(&folder, &view);
        keep_session_dte(&folder, &view);
        let stored = match body.adjustment_id {
            None => Stored::Run,
            Some(adjustment) => {
                Stored::Adjustment(runs::adjustment_metrics(pool, adjustment).await?)
            }
        };
        keep_metrics(&folder, &view, stored);
    }
    let view = match reads_market(&body.kind) {
        true => folder_name(&view, &body.kind),
        false => view,
    };
    let folder = run_folder(Path::new(""), found.owner_id, run);
    let relative = folder.join(ANALYSIS_DIR).join(view);
    let output_path = relative.to_string_lossy().into_owned();
    Ok(Subject {
        id: run,
        beside: body.adjustment_id,
        output_path,
    })
}

async fn compare_subject(
    state: &AppState,
    signed: &SignedIn,
    body: &AnalysisBody,
    analysis: Uuid,
) -> Result<Subject, ApiError> {
    let [first, second] = body.subject_ids[..] else {
        return Err(refused("subject_ids", "two runs"));
    };
    if first == second {
        return Err(refused("subject_ids", "two different runs"));
    }
    if body.adjustment_id.is_some() {
        let problem = "a comparison reads each run's base view";
        return Err(refused("adjustment_id", problem));
    }
    let caller = Caller::of(signed);
    finished_run(state, &caller, first).await?;
    finished_run(state, &caller, second).await?;
    let owner = caller.id;
    Ok(Subject {
        id: first,
        beside: Some(second),
        output_path: format!("users/{owner}/analyses/{analysis}"),
    })
}

async fn sweep_subject(
    state: &AppState,
    signed: &SignedIn,
    body: &AnalysisBody,
) -> Result<Subject, ApiError> {
    let [sweep] = body.subject_ids[..] else {
        return Err(refused("subject_ids", "one sweep"));
    };
    if body.adjustment_id.is_some() {
        return Err(refused("adjustment_id", "a sweep has no adjustments"));
    }
    let pool = state.pool()?;
    let caller = Caller::of(signed);
    if !caller::owns_sweep(pool, &caller, sweep).await? {
        return Err(ApiError::not_found());
    }
    let found = sweeps::by_id(pool, sweep)
        .await?
        .ok_or_else(ApiError::not_found)?;
    if found.status != DONE {
        let status = &found.status;
        let message = format!("a sweep is analysed once it is done; it is {status}");
        return Err(ApiError::conflict(message));
    }
    let folder = sweep_relative(found.owner_id, sweep);
    let output_path = format!("{folder}/{ANALYSIS_DIR}/{BASE_VIEW}");
    Ok(Subject {
        id: sweep,
        beside: None,
        output_path,
    })
}
