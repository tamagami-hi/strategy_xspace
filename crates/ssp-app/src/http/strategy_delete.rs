use crate::auth::session::SignedIn;
use crate::db::run_delete::{self, Refusal};
use crate::db::strategies::{self, Deleted};
use crate::db::strategy_delete::{self, Cited};
use crate::db::sweep_delete;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::http::removal::{Place, to_its_end};
use crate::http::{run_delete as run_route, sweep_delete as sweep_route};
use axum::extract::State;
use axum::http::StatusCode;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::PgConnection;
use uuid::Uuid;

#[derive(Debug, Default, Deserialize)]
pub struct DeleteQuery {
    #[serde(default)]
    pub results: bool,
}

#[derive(Serialize)]
struct Stays {
    kind: &'static str,
    id: Uuid,
    name: String,
    problem: &'static str,
}

struct Results {
    sweeps: Vec<Uuid>,
    runs: Vec<Uuid>,
}

fn stays(kind: &'static str, cited: Cited, refusal: Refusal) -> Option<Stays> {
    let Refusal::Conflict(problem) = refusal else {
        return None;
    };
    Some(Stays {
        kind,
        id: cited.id,
        name: cited.name,
        problem,
    })
}

fn kept(first: &Stays, every: &[Stays]) -> ApiError {
    let Stays {
        kind,
        name,
        problem,
        ..
    } = first;
    let others = match every.len() - 1 {
        0 => String::new(),
        more => format!(" (and {more} more)"),
    };
    ApiError {
        details: every.iter().map(|one| json!(one)).collect(),
        ..ApiError::conflict(format!("the {kind} \"{name}\" stays: {problem}{others}"))
    }
}

async fn checked(
    connection: &mut PgConnection,
    owner: Uuid,
    id: Uuid,
) -> Result<Results, ApiError> {
    let mut results = Results {
        sweeps: Vec::new(),
        runs: Vec::new(),
    };
    let mut staying = Vec::new();
    for sweep in strategy_delete::sweeps_of(connection, id).await? {
        match sweep_delete::check(connection, owner, sweep.id).await? {
            Ok(()) => results.sweeps.push(sweep.id),
            Err(refusal) => staying.extend(stays("sweep", sweep, refusal)),
        }
    }
    for run in strategy_delete::runs_of(connection, id).await? {
        match run_delete::check(connection, owner, run.id).await? {
            Ok(()) => results.runs.push(run.id),
            Err(refusal) => staying.extend(stays("run", run, refusal)),
        }
    }
    match staying.first() {
        None => Ok(results),
        Some(first) => Err(kept(first, &staying)),
    }
}

async fn with_results(state: &AppState, signed: &SignedIn, id: Uuid) -> Result<(), ApiError> {
    let place = Place::of(state, signed);
    let mut transaction = state.pool()?.begin().await?;
    if !strategy_delete::lock(&mut transaction, place.owner, id).await? {
        return Err(ApiError::not_found());
    }
    strategy_delete::lock_jobs(&mut transaction, id).await?;
    let results = checked(&mut transaction, place.owner, id).await?;
    let mut folders = Vec::new();
    for sweep in results.sweeps {
        folders.extend(sweep_route::taken(&mut transaction, &place, sweep).await?);
    }
    for run in results.runs {
        folders.extend(run_route::taken(&mut transaction, &place, run).await?);
    }
    if strategies::delete(&mut transaction, place.owner, id).await? == Deleted::Cited {
        strategy_delete::hide(&mut transaction, id, place.now).await?;
    }
    transaction.commit().await?;
    place.clear(folders).await;
    Ok(())
}

async fn alone(state: &AppState, signed: &SignedIn, id: Uuid) -> Result<(), ApiError> {
    let mut transaction = state.pool()?.begin().await?;
    if !strategy_delete::lock(&mut transaction, signed.user.id, id).await? {
        return Err(ApiError::not_found());
    }
    match strategies::delete(&mut transaction, signed.user.id, id).await? {
        Deleted::Gone => Ok(transaction.commit().await?),
        Deleted::NotFound => Err(ApiError::not_found()),
        Deleted::Cited => Err(ApiError::conflict(
            "a run, sweep, trial or hold-out cites this strategy: archive it instead",
        )),
    }
}

pub async fn delete(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(query): Params<DeleteQuery>,
) -> Result<StatusCode, ApiError> {
    to_its_end(async move {
        match query.results {
            true => with_results(&state, &signed, id).await,
            false => alone(&state, &signed, id).await,
        }
    })
    .await
}
