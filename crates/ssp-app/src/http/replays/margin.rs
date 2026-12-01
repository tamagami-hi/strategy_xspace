use super::{answered, refused, session_of};
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::replay::grid::MILLIS;
use crate::replay::margin::{Booked, NO_STRATEGY, UNCONFIGURED, margin_view, unknown_view};
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::Value;
use ssp_core::span::folder::{SpanFolder, TABLES_FOLDER};
use uuid::Uuid;

const NOT_REACHED: &str = "a second of the day the replay has reached";

#[derive(Debug, Deserialize)]
pub struct MarginAsked {
    pub ts: Option<u64>,
}

fn second_asked(first: u64, reached: u64, ts: Option<u64>) -> Result<u64, ApiError> {
    match ts {
        None => Ok(reached),
        Some(ts) if (first * MILLIS..=reached * MILLIS).contains(&ts) => Ok(ts / MILLIS),
        Some(_) => Err(refused("ts", NOT_REACHED)),
    }
}

fn folder_of(state: &AppState) -> Option<SpanFolder> {
    let published = state.span_dir.clone()?;
    let tables = state.app_data.as_ref()?.join(TABLES_FOLDER);
    Some(SpanFolder::new(published, tables))
}

pub async fn margin(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(asked): Params<MarginAsked>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    handle.touch(state.clock.now());
    let booked = handle.margin_book().await.map_err(answered)?;
    let booked = booked.map_err(ApiError::internal)?;
    let second = second_asked(handle.first_second, booked.second(), asked.ts)?;
    let Booked::Book(book) = booked else {
        return Ok(Json(unknown_view(second, NO_STRATEGY)));
    };
    let Some(folder) = folder_of(&state) else {
        return Ok(Json(unknown_view(second, UNCONFIGURED)));
    };
    let read = tokio::task::spawn_blocking(move || margin_view(&book, second, &folder));
    let answer = read.await.map_err(ApiError::internal)?;
    answer.map(Json).map_err(ApiError::internal)
}
