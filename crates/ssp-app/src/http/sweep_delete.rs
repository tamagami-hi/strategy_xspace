use crate::auth::session::SignedIn;
use crate::db::sweep_delete;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Ids;
use crate::http::removal::{Folder, Place, refused, to_its_end};
use crate::jobs::sweep::sweep_folder;
use axum::extract::State;
use axum::http::StatusCode;
use sqlx::PgConnection;
use uuid::Uuid;

pub(crate) async fn taken(
    connection: &mut PgConnection,
    place: &Place,
    id: Uuid,
) -> Result<Vec<Folder>, ApiError> {
    let trials = sweep_delete::trials_of(connection, id).await?;
    place.keep_series(connection, trials).await?;
    let runs = sweep_delete::trial_runs(connection, id).await?;
    let comparisons = sweep_delete::remove(connection, id, place.now).await?;
    let trial = |run| place.run("sweeps: the folder of trial", run);
    let sweep = place.data.as_deref().map(|data| Folder {
        what: "sweeps: the folder of",
        id,
        at: sweep_folder(data, place.owner, id),
    });
    Ok(runs
        .into_iter()
        .filter_map(trial)
        .chain(sweep)
        .chain(place.comparisons(comparisons))
        .collect())
}

async fn gone(state: &AppState, signed: &SignedIn, id: Uuid) -> Result<(), ApiError> {
    let place = Place::of(state, signed);
    let mut transaction = state.pool()?.begin().await?;
    sweep_delete::lock_jobs(&mut transaction, place.owner, id).await?;
    sweep_delete::check(&mut transaction, place.owner, id)
        .await?
        .map_err(refused)?;
    let folders = taken(&mut transaction, &place, id).await?;
    transaction.commit().await?;
    place.clear(folders).await;
    Ok(())
}

pub async fn delete(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
) -> Result<StatusCode, ApiError> {
    to_its_end(async move { gone(&state, &signed, id).await }).await
}
