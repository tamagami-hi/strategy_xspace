use super::open::{NewReplay, Watching, most_replays, session_opened};
use super::{day_refused, refused};
use crate::auth::session::SignedIn;
use crate::http::AppState;
use crate::http::candle_days::{INDEX, STOCK, candle_root, listed_kinds};
use crate::http::error::ApiError;
use crate::http::replays::registered::registry_read;
use crate::replay::attach::{AttachBody, attached_of};
use crate::replay::attach_candles::{Walked, minute_attached, minutes_asked};
use crate::replay::candle_future::futures_listed;
use crate::replay::day::{ReplayDay, Watched};
use axum::Json;
use axum::http::StatusCode;
use serde_json::{Map, Value, json};
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::Underlying;
use ssp_core::backtest::input::DAY_BUDGET_BYTES;
use ssp_core::candles::replay_day::{CandleDayError, CandleReplayDay};
use ssp_core::clock::ClockError;
use ssp_core::registry::table::Registry;
use std::sync::Arc;
use time::Date;

const ARCHIVE: &str = "archive";
const CANDLES: &str = "candles";
const SOURCES: &str = "archive or candles";
const NO_CHAIN: &str = "no chain file for this day";
const LAST_PRICES: [Column; 1] = [Column::Price(PriceField::Ltp)];

pub(super) fn candles_asked(source: Option<&str>) -> Result<bool, ApiError> {
    match source {
        None | Some(ARCHIVE) => Ok(false),
        Some(CANDLES) => Ok(true),
        Some(_) => Err(refused("source", SOURCES)),
    }
}

fn candle_refused(error: CandleDayError) -> ApiError {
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
    let (futures, no_futures) = futures_listed(day);
    json!({
        "files": files,
        "refused_frames": refused,
        "no_chain": spot_only.then_some(NO_CHAIN),
        "futures": futures,
        "no_futures": no_futures,
    })
}

type Read = Result<CandleReplayDay, CandleDayError>;

async fn candle_day(
    watched: Watched,
    budget: usize,
    read: impl FnOnce() -> Read + Send + 'static,
) -> Result<(Watching, Value), ApiError> {
    let read = tokio::task::spawn_blocking(read);
    let day = read.await.map_err(ApiError::internal)?;
    let day = day.map_err(candle_refused)?;
    if day.is_empty() {
        return Err(ApiError::not_found());
    }
    let bytes = day.heap_bytes();
    if bytes > budget {
        return Err(day_refused(&ClockError::OverBudget { bytes, budget }));
    }
    let spot_only = matches!(watched, Watched::Index(_)) && !day.has_chain();
    let candles = candles_view(&day, spot_only);
    let day = ReplayDay::Candles(Arc::new(day));
    Ok(((watched, day, None, Registry::default()), candles))
}

async fn minutes_followed(
    state: &AppState,
    signed: &SignedIn,
    (asked, walked): (&AttachBody, Walked),
    (watched, day, _, _): Watching,
    date: Date,
) -> Result<Watching, ApiError> {
    let attached = attached_of(state, signed, asked, (&watched, &walked), date).await?;
    let registry = registry_read(state)?;
    let attached = minute_attached(state, attached, walked, date, registry.clone()).await?;
    Ok((watched, day, Some(attached), registry))
}

pub(super) async fn open_candles(
    state: &AppState,
    signed: &SignedIn,
    body: &NewReplay,
    date: Date,
) -> Result<(StatusCode, Json<Value>), ApiError> {
    let root = candle_root(state)?;
    let walked = body.strategy.as_ref().map(minutes_asked).transpose()?;
    let most = most_replays(state).await?;
    let kinds = listed_kinds(state, &body.underlying)?;
    let index = Underlying::from_name(&body.underlying).filter(|_| kinds.contains(&INDEX));
    let (watching, candles) = match index {
        Some(underlying) => {
            let read = move || CandleReplayDay::open_index(&root, underlying, date, &LAST_PRICES);
            candle_day(Watched::Index(underlying), DAY_BUDGET_BYTES, read).await?
        }
        None if kinds.contains(&STOCK) || !state.stock_lists.read().is_read(date) => {
            let symbol = body.underlying.clone();
            let watched = Watched::Stock(symbol.clone());
            let read = move || CandleReplayDay::open_stock(&root, &symbol, date, &LAST_PRICES);
            candle_day(watched, DAY_BUDGET_BYTES, read).await?
        }
        None => return Err(ApiError::not_found()),
    };
    let watching = match (&body.strategy, walked) {
        (Some(asked), Some(walked)) => {
            minutes_followed(state, signed, (asked, walked), watching, date).await?
        }
        _ => watching,
    };
    let mut answer = session_opened(state, signed, most, watching).await?;
    answer["source"] = json!(CANDLES);
    answer["candles"] = candles;
    Ok((StatusCode::CREATED, Json(answer)))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/app/http/replays/candle_open.rs"]
mod tests;
