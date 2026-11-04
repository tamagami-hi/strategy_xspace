use crate::auth::session::SignedIn;
use crate::db::caller::{self, Caller, ReadAs};
use crate::db::{runs, sweeps};
use crate::http::AppState;
use crate::http::analyses::{AnalysisBody, refused};
use crate::http::error::ApiError;
use crate::jobs::builder::run_folder;
use crate::jobs::sweep::sweep_relative;
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use std::path::Path;
use uuid::Uuid;

const DONE: &str = "done";

pub(super) struct Subject {
    pub(super) id: Uuid,
    pub(super) output_path: String,
}

pub(super) async fn subject_of(
    state: &AppState,
    signed: &SignedIn,
    body: &AnalysisBody,
) -> Result<Subject, ApiError> {
    match body.subject_kind.as_str() {
        "sweep" => sweep_subject(state, signed, body).await,
        _ => run_subject(state, signed, body).await,
    }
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
    let caller = Caller::of(signed);
    if !caller::owns_run(pool, &caller, run).await? {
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
    let view = match body.adjustment_id {
        None => BASE_VIEW.to_string(),
        Some(adjustment) if runs::has_adjustment(pool, run, adjustment).await? => {
            adjustment.to_string()
        }
        Some(_) => return Err(ApiError::not_found()),
    };
    let folder = run_folder(Path::new(""), found.owner_id, run);
    let relative = folder.join(ANALYSIS_DIR).join(view);
    let output_path = relative.to_string_lossy().into_owned();
    Ok(Subject {
        id: run,
        output_path,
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
    let read = caller::sweep(pool, &caller, sweep, state.clock.now()).await?;
    read.filter(|read| ReadAs::may_write(*read))
        .ok_or_else(ApiError::not_found)?;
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
        output_path,
    })
}
