use super::{answered, refused, session_of};
use crate::auth::session::SignedIn;
use crate::db::tables;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::http::market_data::feed_of;
use crate::http::replays::scanned::chain_scanned;
use crate::replay::day::{ReplayDay, Watched};
use crate::replay::grid::MILLIS;
use crate::replay::payoff::PayoffBook;
use crate::replay::payoff_market::{Cause, Market, Tables};
use crate::replay::payoff_view::payoff_view;
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::Value;
use ssp_core::archive::layout::Underlying;
use ssp_core::feed::chain::{ChainQuery, Strikes};
use ssp_core::tables::{RiskFreeRateRow, SessionRow};
use std::collections::BTreeSet;
use uuid::Uuid;

const BOOK_REFUSED: &str = "book_refused";
const REACHED: &str = "a second of the day the replay has reached";
const LEG_IDS: &str = "leg ids of the book, joined by commas";
const LAST_OF_A_SECOND: u64 = MILLIS - 1;
const STOCK_DAY: &str = "a stock's day has no option chain";
const NO_CHAIN_FILE: &str = "no chain file for this day";

#[derive(Debug, Deserialize)]
pub struct PayoffAsked {
    pub ts: Option<u64>,
    pub include: Option<String>,
}

fn included(text: Option<&str>) -> Result<Option<BTreeSet<u16>>, ApiError> {
    let Some(text) = text else {
        return Ok(None);
    };
    let ids = text.split(',').map(|id| id.trim().parse::<u16>());
    let ids = ids.collect::<Result<BTreeSet<u16>, _>>();
    ids.map(Some).map_err(|_| refused("include", LEG_IDS))
}

async fn second_of(handle: &crate::replay::Handle, ts: Option<u64>) -> Result<u64, ApiError> {
    let state = handle.state().await.map_err(answered)?;
    let reached = state["ts"].as_u64().unwrap_or_default();
    match ts {
        None => Ok(reached / MILLIS),
        Some(ts) if (handle.first_second * MILLIS..=reached).contains(&ts) => Ok(ts / MILLIS),
        Some(_) => Err(refused("ts", REACHED)),
    }
}

struct Rows {
    rates: Vec<RiskFreeRateRow>,
    sessions: Vec<SessionRow>,
}

async fn market_of(
    state: &AppState,
    handle: &crate::replay::Handle,
    book: &PayoffBook,
    rows: &Rows,
) -> Result<Market, ApiError> {
    let tables = Tables {
        rates: &rows.rates,
        sessions: &rows.sessions,
        date: book.date,
        exchange: book.exchange,
    };
    let ts_ms = book.second * MILLIS;
    let day = handle.day.upgrade().ok_or_else(ApiError::not_found)?;
    let underlying = match (&handle.watched, day) {
        (_, ReplayDay::Candles(day)) => {
            let options = book.options();
            return Ok(Market::of_candles(&day, book.second, &tables, &options));
        }
        (Watched::Index(underlying), ReplayDay::Chain(_)) => *underlying,
        _ => return Ok(Market::unpriced(ts_ms, &Cause::new("no_chain", STOCK_DAY))),
    };
    chain_market(state, underlying, ts_ms, tables).await
}

async fn chain_market(
    state: &AppState,
    underlying: Underlying,
    ts_ms: u64,
    tables: Tables<'_>,
) -> Result<Market, ApiError> {
    if !chain_scanned(state, underlying, tables.date).await? {
        return Ok(Market::unpriced(
            ts_ms,
            &Cause::new("no_chain", NO_CHAIN_FILE),
        ));
    }
    let feed = feed_of(state)?;
    let query = ChainQuery {
        underlying,
        ts_ms: ts_ms + LAST_OF_A_SECOND,
        strikes: Strikes::All,
        greeks: true,
        allow_untrusted: false,
    };
    let (rates, sessions) = (tables.rates.to_vec(), tables.sessions.to_vec());
    let chain = tokio::task::spawn_blocking(move || feed.chain(&query, &rates, &sessions));
    let chain = chain.await.map_err(ApiError::internal)?;
    let chain = chain.map_err(ApiError::from_feed)?;
    Ok(Market::of_chain(&chain, &tables))
}

pub async fn payoff(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(asked): Params<PayoffAsked>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    handle.touch(state.clock.now());
    let include = included(asked.include.as_deref())?;
    let second = second_of(&handle, asked.ts).await?;
    let book = handle.payoff_book(second).await.map_err(answered)?;
    let book = book
        .map_err(|refusal| ApiError::book_refused(BOOK_REFUSED, refusal.code(), refusal.words()))?;
    if let Some(ids) = &include {
        let held = |id: &u16| book.legs.iter().any(|held| held.leg.id == *id);
        if !ids.iter().all(held) {
            return Err(refused("include", LEG_IDS));
        }
    }
    let pool = state.pool()?;
    let rows = Rows {
        rates: tables::risk_free_rates(pool)
            .await
            .map_err(ApiError::internal)?,
        sessions: tables::sessions(pool).await.map_err(ApiError::internal)?,
    };
    let market = market_of(&state, &handle, &book, &rows).await?;
    let tables = Tables {
        rates: &rows.rates,
        sessions: &rows.sessions,
        date: book.date,
        exchange: book.exchange,
    };
    Ok(Json(payoff_view(&book, include.as_ref(), &market, &tables)))
}
