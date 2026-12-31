use super::{desk_of, start_of};
use crate::auth::session::SignedIn;
use crate::db::tables;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::extract::{Ids, Params};
use crate::http::replays::iv::{quotes_read, read_alone};
use crate::http::replays::{refused, session_of};
use crate::replay::day::{ReplayDay, Watched};
use crate::replay::iv::{IvOf, iv_view_by};
use crate::replay::whatif::money::{each_second, iv_candles, straddle_candles, straddle_seconds};
use axum::Json;
use axum::extract::State;
use serde::Deserialize;
use serde_json::Value;
use ssp_core::market_table::minutes::Pricing;
use std::collections::BTreeMap;
use uuid::Uuid;

const ONE_OF: &str = "atm_straddle or atm_iv";

#[derive(Debug, Deserialize)]
pub struct RealAsked {
    pub of: String,
}

pub async fn real(
    State(state): State<AppState>,
    signed: SignedIn,
    Ids(id): Ids<Uuid>,
    Params(asked): Params<RealAsked>,
) -> Result<Json<Value>, ApiError> {
    let handle = session_of(&state, &signed, id)?;
    handle.touch(state.clock.now());
    let is_iv = match asked.of.as_str() {
        "atm_straddle" => false,
        "atm_iv" => true,
        _ => return Err(refused("of", ONE_OF)),
    };
    let desk = desk_of(&state, &handle.watched).await?;
    let start = start_of(&state, &handle, &desk).await?;
    let day = handle.day.upgrade().ok_or_else(ApiError::not_found)?;
    let answer = match (day, &handle.watched) {
        (ReplayDay::Candles(day), _) if is_iv => {
            let pool = state.pool()?;
            let rates = tables::risk_free_rates(pool).await;
            let rates = rates.map_err(ApiError::internal)?;
            let sessions = tables::sessions(pool).await.map_err(ApiError::internal)?;
            let read = read_alone(move || {
                let pricing = Pricing {
                    rates: &rates,
                    sessions: &sessions,
                };
                iv_candles(&day, &start, pricing)
            });
            Some(read.await?)
        }
        (ReplayDay::Candles(day), _) => read_alone(move || straddle_candles(&day, &start)).await?,
        (ReplayDay::Chain(day), Watched::Index(underlying)) if is_iv => {
            let of_day = (*underlying, day.date());
            let strikes = read_alone(move || each_second(&day, &start)).await?;
            let strikes: BTreeMap<u64, Option<i64>> = strikes.into_iter().collect();
            let read = quotes_read(&state, of_day, move |quotes, pricing| {
                let strike = |second: &u64| strikes.get(second).copied().flatten();
                iv_view_by(
                    quotes,
                    |second| IvOf::Both {
                        strike: strike(&second),
                    },
                    pricing,
                )
            });
            Some(read.await?)
        }
        (ReplayDay::Chain(day), _) => read_alone(move || straddle_seconds(&day, &start)).await?,
        (ReplayDay::Stock(_), _) => None,
    };
    answer.map(Json).ok_or_else(ApiError::not_found)
}
