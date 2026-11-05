use crate::auth::session::SignedIn;
use crate::db::run_delete::Refusal;
use crate::db::sweep_delete;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Ids;
use crate::http::run_delete::{keep_series, remove_comparisons, remove_folder, removed};
use crate::jobs::sweep::sweep_folder;
use axum::extract::State;
use axum::http::StatusCode;
use uuid::Uuid;

pub async fn delete(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<StatusCode, ApiError> {
    let owner = signed.user.id;
    let mut transaction = state.pool()?.begin().await?;
    match sweep_delete::check(&mut transaction, owner, id).await? {
        Ok(()) => {}
        Err(Refusal::NotFound) => return Err(ApiError::not_found()),
        Err(Refusal::Conflict(problem)) => return Err(ApiError::conflict(problem)),
    }
    if let Some(data) = &state.app_data {
        let trials = sweep_delete::trials_of(&mut transaction, id).await?;
        keep_series(&mut transaction, data, owner, &trials).await?;
    }
    let runs = sweep_delete::trial_runs(&mut transaction, id).await?;
    let comparisons = sweep_delete::remove(&mut transaction, id, state.clock.now()).await?;
    transaction.commit().await?;
    let Some(data) = &state.app_data else {
        return Ok(StatusCode::NO_CONTENT);
    };
    for run in runs {
        if let Err(error) = remove_folder(data, owner, run) {
            tracing::warn!("sweeps: the folder of trial {run} stayed: {error}");
        }
    }
    if let Err(error) = removed(data, owner, id, &sweep_folder(data, owner, id)) {
        tracing::warn!("sweeps: the folder of {id} stayed: {error}");
    }
    remove_comparisons(data, owner, &comparisons);
    Ok(StatusCode::NO_CONTENT)
}
