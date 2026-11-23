use crate::auth::session::SignedIn;
use crate::db::run_delete;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::Ids;
use crate::http::removal::{Folder, Place, refused, to_its_end};
use axum::extract::State;
use axum::http::StatusCode;
use sqlx::PgConnection;
use uuid::Uuid;

pub(crate) async fn taken(
    connection: &mut PgConnection,
    place: &Place,
    id: Uuid,
) -> Result<Vec<Folder>, ApiError> {
    let trials = run_delete::trials_of(connection, id).await?;
    place.keep_series(connection, trials).await?;
    let comparisons = run_delete::remove(connection, id, place.now).await?;
    let run = place.run("runs: the folder of", id);
    Ok(run
        .into_iter()
        .chain(place.comparisons(comparisons))
        .collect())
}

async fn gone(state: &AppState, signed: &SignedIn, id: Uuid) -> Result<(), ApiError> {
    let place = Place::of(state, signed);
    let mut transaction = state.pool()?.begin().await?;
    run_delete::lock_jobs(&mut transaction, place.owner, id).await?;
    run_delete::check(&mut transaction, place.owner, id)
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
