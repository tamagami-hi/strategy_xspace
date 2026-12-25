use super::open::{NewReplay, Watching, most_replays, session_opened};
use super::{day_refused, refused};
use crate::auth::session::SignedIn;
use crate::db::source_days;
use crate::http::AppState;
use crate::http::candle_days::{INDEX, STOCK, candle_root, listed_kinds};
use crate::http::error::ApiError;
use crate::replay::attach::{AttachBody, attached_of};
use crate::replay::attach_candles::{Walked, minute_attached, minutes_asked};
use crate::replay::candle_future::futures_listed;
use crate::replay::day::{ReplayDay, Watched};
use crate::replay::shown_shares::{ShownShares, shown_shares};
use axum::Json;
use axum::http::StatusCode;
use serde_json::{Map, Value, json};
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::Underlying;
use ssp_core::backtest::RefusedCandle;
use ssp_core::backtest::input::DAY_BUDGET_BYTES;
use ssp_core::candles::error::CandleFileError;
use ssp_core::candles::names::{Place, Segment};
use ssp_core::candles::replay_day::{CandleDayError, CandleReplayDay, ReadChain};
use ssp_core::clock::ClockError;
use std::sync::{Arc, Mutex, PoisonError};
use time::Date;

const ARCHIVE: &str = "archive";
const CANDLES: &str = "candles";
const SOURCES: &str = "archive or candles";
const NO_CHAIN: &str = "no chain file for this day";
const NO_CASH_CANDLE: &str = "no cash candle that day";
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

fn holds_cash(day: &CandleReplayDay) -> bool {
    day.files()
        .iter()
        .filter_map(|file| Place::of_relative(file).ok())
        .any(|place| place.segment == Segment::Equity)
}

fn candles_view(day: &CandleReplayDay, spot_only: bool, no_cash: bool) -> Value {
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
        "no_spot": no_cash.then_some(NO_CASH_CANDLE),
        "futures": futures,
        "no_futures": no_futures,
    })
}

type Read = Result<(CandleReplayDay, Option<ReadChain>), CandleDayError>;

type Noted = Arc<Mutex<Option<RefusedCandle>>>;

fn noting(
    date: Date,
    noted: &Noted,
    read: impl FnOnce() -> Read + Send + 'static,
) -> impl FnOnce() -> Read + Send + 'static {
    let noted = Arc::clone(noted);
    move || {
        let read = read();
        if let Err(CandleDayError::Refused { file, error }) = &read
            && !matches!(error, CandleFileError::Read(_))
        {
            *noted.lock().unwrap_or_else(PoisonError::into_inner) =
                RefusedCandle::of(date, file, error);
        }
        read
    }
}

async fn put_noted(state: &AppState, noted: &Noted) -> Result<(), ApiError> {
    let refused = noted.lock().unwrap_or_else(PoisonError::into_inner).take();
    let refused: Vec<RefusedCandle> = refused.into_iter().collect();
    if !refused.is_empty() {
        source_days::put_refused_candles(state.pool()?, &refused).await?;
    }
    Ok(())
}

type Opened = (Watching, Value, Option<ReadChain>);

fn with_share_prices((watching, mut candles, chain): Opened, shares: &ShownShares) -> Opened {
    let words = match &watching.1 {
        ReplayDay::Candles(day) => shares.words(day),
        _ => None,
    };
    if let Some(words) = words {
        candles["share_prices"] = json!(words);
    }
    (watching, candles, chain)
}

async fn candle_day(
    watched: Watched,
    budget: usize,
    read: impl FnOnce() -> Read + Send + 'static,
) -> Result<Opened, ApiError> {
    let read = tokio::task::spawn_blocking(read);
    let read = read.await.map_err(ApiError::internal)?;
    let (day, chain) = read.map_err(candle_refused)?;
    if day.is_empty() {
        return Err(ApiError::not_found());
    }
    let bytes = day.heap_bytes();
    if bytes > budget {
        return Err(day_refused(&ClockError::OverBudget { bytes, budget }));
    }
    let spot_only = matches!(watched, Watched::Index(_)) && !day.has_chain();
    let no_cash = matches!(watched, Watched::Stock(_)) && !holds_cash(&day);
    let candles = candles_view(&day, spot_only, no_cash);
    let day = ReplayDay::Candles(Arc::new(day));
    Ok(((watched, day, None), candles, chain))
}

async fn minutes_followed(
    state: &AppState,
    signed: &SignedIn,
    (asked, walked): (&AttachBody, Walked),
    ((watched, day, _), chain): (Watching, Option<ReadChain>),
    date: Date,
) -> Result<Watching, ApiError> {
    let attached = attached_of(state, signed, asked, (&watched, &walked), date).await?;
    let attached = minute_attached(state, attached, (walked, chain), date).await?;
    Ok((watched, day, Some(attached)))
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
    let noted = Noted::default();
    let opened = match index {
        Some(underlying) => {
            let read =
                move || CandleReplayDay::open_index_read(&root, underlying, date, &LAST_PRICES);
            let read = noting(date, &noted, read);
            candle_day(Watched::Index(underlying), DAY_BUDGET_BYTES, read).await
        }
        None if kinds.contains(&STOCK) || !state.stock_lists.read().is_read(date) => {
            let symbol = body.underlying.clone();
            let watched = Watched::Stock(symbol.clone());
            let shares = shown_shares(state, (&symbol, date), body.strategy.as_ref()).await?;
            let scale = shares.scale(&root);
            let read = move || {
                CandleReplayDay::open_stock(&root, &symbol, date, &LAST_PRICES, scale.as_ref())
                    .map(|day| (day, None))
            };
            let opened = candle_day(watched, DAY_BUDGET_BYTES, noting(date, &noted, read)).await;
            opened.map(|opened| with_share_prices(opened, &shares))
        }
        None => return Err(ApiError::not_found()),
    };
    put_noted(state, &noted).await?;
    let (watching, candles, chain) = opened?;
    let watching = match (&body.strategy, walked) {
        (Some(asked), Some(walked)) => {
            minutes_followed(state, signed, (asked, walked), (watching, chain), date).await?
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
