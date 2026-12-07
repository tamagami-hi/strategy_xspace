use super::open::{NewReplay, Watching, most_replays, session_opened};
use super::refused;
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::candle_days::{INDEX, candle_root, listed_kinds};
use crate::http::error::ApiError;
use crate::replay::day::{ReplayDay, Watched};
use axum::Json;
use axum::http::StatusCode;
use serde_json::{Map, Value, json};
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::Underlying;
use ssp_core::candles::replay_day::{CandleDayError, CandleReplayDay};
use ssp_core::registry::table::Registry;
use std::sync::Arc;
use time::Date;

const ARCHIVE: &str = "archive";
const CANDLES: &str = "candles";
const SOURCES: &str = "archive or candles";
const NO_CHAIN: &str = "no chain file for this day";
const WAITS_FOR_OHLC: &str = "a strategy cannot run on a candle day yet: it needs the OHLC data mode (ENG-3), which waits for C1 (SIM-16)";
const LAST_PRICES: [Column; 1] = [Column::Price(PriceField::Ltp)];

pub(super) fn candles_asked(source: Option<&str>) -> Result<bool, ApiError> {
    match source {
        None | Some(ARCHIVE) => Ok(false),
        Some(CANDLES) => Ok(true),
        Some(_) => Err(refused("source", SOURCES)),
    }
}

fn day_refused(error: CandleDayError) -> ApiError {
    match error {
        CandleDayError::Unclassified { .. }
        | CandleDayError::Missing { .. }
        | CandleDayError::NotListed { .. } => ApiError::not_found(),
        CandleDayError::Refused { .. } | CandleDayError::Column(_) => ApiError::internal(error),
    }
}

fn candles_view(day: &CandleReplayDay, spot_only: bool) -> Value {
    let files: Vec<String> = day
        .files()
        .iter()
        .map(|file| file.display().to_string())
        .collect();
    let refused: Map<String, Value> = day
        .refused()
        .iter()
        .map(|(refusal, count)| (refusal.name().to_string(), json!(count)))
        .collect();
    json!({
        "files": files,
        "refused_frames": refused,
        "no_chain": spot_only.then_some(NO_CHAIN),
    })
}

async fn index_day(
    state: &AppState,
    underlying: Underlying,
    date: Date,
) -> Result<(Watching, Value), ApiError> {
    let root = candle_root(state)?;
    let read = tokio::task::spawn_blocking(move || {
        CandleReplayDay::open_index(&root, underlying, date, &LAST_PRICES)
    });
    let day = read.await.map_err(ApiError::internal)?;
    let day = day.map_err(day_refused)?;
    if day.is_empty() {
        return Err(ApiError::not_found());
    }
    let candles = candles_view(&day, !day.has_chain());
    let day = ReplayDay::Candles(Arc::new(day));
    let watched = Watched::Index(underlying);
    Ok(((watched, day, None, Registry::default()), candles))
}

pub(super) async fn open_candles(
    state: &AppState,
    signed: &SignedIn,
    body: &NewReplay,
    date: Date,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    candle_root(state)?;
    if body.strategy.is_some() {
        return Err(ApiError::unconfigured(WAITS_FOR_OHLC));
    }
    let most = most_replays(state).await?;
    let kinds = listed_kinds(state, &body.underlying)?;
    let index = Underlying::from_name(&body.underlying).filter(|_| kinds.contains(&INDEX));
    let underlying = index.ok_or_else(ApiError::not_found)?;
    let (watching, candles) = index_day(state, underlying, date).await?;
    let mut answer = session_opened(state, signed, most, watching)?;
    answer["source"] = json!(CANDLES);
    answer["candles"] = candles;
    Ok((StatusCode::CREATED, Json(answer)))
}
