use crate::auth::login::detail;
use crate::auth::session::SignedIn;
use crate::db::caller::Caller;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Body;
use crate::http::run_setup::{NewRunBody, prepared};
use crate::http::runs::{queued, starts_after};
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use serde::Deserialize;
use serde_json::{Value, json};

const RUNS: &str = "runs";
const PAIRED: &str = "a per_second run and an ohlc run";
const SAME: &str = "one strategy version over one range";

#[derive(Debug, Deserialize)]
pub struct PairBody {
    pub runs: Vec<NewRunBody>,
}

fn refused(problem: &str) -> ApiError {
    ApiError::validation("the pair is refused", vec![detail(RUNS, problem)])
}

fn paired(runs: &[NewRunBody]) -> Result<(), ApiError> {
    let [first, second] = runs else {
        return Err(refused(PAIRED));
    };
    let mut modes = [first.data_mode.as_str(), second.data_mode.as_str()];
    modes.sort_unstable();
    if modes != ["ohlc", "per_second"] {
        return Err(refused(PAIRED));
    }
    let asked = |run: &NewRunBody| {
        let range = (run.date_from.clone(), run.date_to.clone());
        (run.strategy_id, run.strategy_version, range)
    };
    if asked(first) != asked(second) {
        return Err(refused(SAME));
    }
    Ok(())
}

pub async fn create(
    State(state): State<AppState>,
    signed: SignedIn,
    Body(body): Body<PairBody>,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    paired(&body.runs)?;
    let caller = Caller::of(&signed);
    let mut ready = Vec::new();
    for run in &body.runs {
        ready.push(prepared(&state, &caller, run).await?);
    }
    let mut transaction = state.pool()?.begin().await?;
    let mut runs = Vec::new();
    for (run, prepared) in body.runs.iter().zip(&ready) {
        runs.push(queued(&mut transaction, (&state, &signed), run, prepared).await?);
    }
    transaction.commit().await?;
    let answer = json!({ "runs": runs, "starts_after_ts": starts_after(&state).await? });
    Ok((StatusCode::ACCEPTED, Json(answer)))
}
