use crate::auth::session::SignedIn;
use crate::db::run_delete::{self, Comparison, Refusal, Trial};
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Ids;
use crate::jobs::builder::run_folder;
use axum::extract::State;
use axum::http::StatusCode;
use sqlx::PgConnection;
use std::fs;
use std::io;
use std::path::Path;
use uuid::Uuid;

const DELETED: &str = ".deleted";
const TRIALS: &str = "trials";

fn user_path(owner: Uuid, trial: Uuid) -> String {
    format!("users/{owner}/{TRIALS}/{trial}.parquet")
}

fn kept_copy(data: &Path, from: &str, to: &str) -> io::Result<bool> {
    let (from, to) = (data.join(from), data.join(to));
    if let Some(folder) = to.parent() {
        fs::create_dir_all(folder)?;
    }
    match fs::copy(from, to) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(error),
    }
}

pub(crate) async fn keep_series(
    connection: &mut PgConnection,
    data: &Path,
    owner: Uuid,
    trials: &[Trial],
) -> Result<(), ApiError> {
    for trial in trials {
        let path = user_path(owner, trial.id);
        if kept_copy(data, &trial.daily_path, &path).map_err(ApiError::internal)? {
            run_delete::move_trial(connection, trial.id, &path).await?;
        } else {
            tracing::warn!("runs: trial {} had no series to keep", trial.id);
        }
    }
    Ok(())
}

pub(crate) fn remove_folder(data: &Path, owner: Uuid, id: Uuid) -> io::Result<()> {
    removed(data, owner, id, &run_folder(data, owner, id))
}

pub(crate) fn removed(data: &Path, owner: Uuid, id: Uuid, folder: &Path) -> io::Result<()> {
    if !folder.exists() {
        return Ok(());
    }
    let deleted = data.join("users").join(owner.to_string()).join(DELETED);
    fs::create_dir_all(&deleted)?;
    let moved = deleted.join(id.to_string());
    fs::rename(folder, &moved)?;
    fs::remove_dir_all(moved)
}

pub(crate) fn remove_comparisons(data: &Path, owner: Uuid, comparisons: &[Comparison]) {
    for Comparison { id, output_path } in comparisons {
        if let Err(error) = removed(data, owner, *id, &data.join(output_path)) {
            tracing::warn!("analyses: the folder of comparison {id} stayed: {error}");
        }
    }
}

pub async fn delete(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<StatusCode, ApiError> {
    let owner = signed.user.id;
    let mut transaction = state.pool()?.begin().await?;
    match run_delete::check(&mut transaction, owner, id).await? {
        Ok(()) => {}
        Err(Refusal::NotFound) => return Err(ApiError::not_found()),
        Err(Refusal::Conflict(problem)) => return Err(ApiError::conflict(problem)),
    }
    if let Some(data) = &state.app_data {
        let trials = run_delete::trials_of(&mut transaction, id).await?;
        keep_series(&mut transaction, data, owner, &trials).await?;
    }
    let comparisons = run_delete::remove(&mut transaction, id, state.clock.now()).await?;
    transaction.commit().await?;
    let Some(data) = &state.app_data else {
        return Ok(StatusCode::NO_CONTENT);
    };
    if let Err(error) = remove_folder(data, owner, id) {
        tracing::warn!("runs: the folder of {id} stayed: {error}");
    }
    remove_comparisons(data, owner, &comparisons);
    Ok(StatusCode::NO_CONTENT)
}
