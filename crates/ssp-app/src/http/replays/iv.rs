use super::day_refused;
use crate::db::tables;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::replays::scanned::scan_holding;
use crate::replay::day::ReplayDay;
use crate::replay::iv::{IvOf, Pricing, iv_view};
use crate::replay::open_day;
use crate::replay::series::Of;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::{MatrixKind, Underlying};
use ssp_core::exchange::{UnderlyingKind, exchange_of};
use ssp_core::instrument::InstrumentKey;
use ssp_core::instrument::of_day::{option_key as key_of_option, spot_key};
use ssp_core::scan::source_of;
use std::sync::{Arc, LazyLock};
use time::Date;
use tokio::sync::Semaphore;

static IV_READS: LazyLock<Arc<Semaphore>> = LazyLock::new(|| Arc::new(Semaphore::new(1)));

pub(super) async fn iv_series(
    state: &AppState,
    underlying: Underlying,
    date: Date,
    of: IvOf,
) -> Result<Value, ApiError> {
    let view = move |quotes, pricing: &Pricing<'_>| iv_view(quotes, of, pricing);
    quotes_read(state, (underlying, date), view).await
}

pub(crate) async fn quotes_read(
    state: &AppState,
    (underlying, date): (Underlying, Date),
    view: impl FnOnce(DayColumns, &Pricing<'_>) -> Value + Send + 'static,
) -> Result<Value, ApiError> {
    let source = source_of(underlying);
    scan_holding(state, underlying.name(), date, &source).await?;
    let pool = state.pool()?;
    let rates = tables::risk_free_rates(pool)
        .await
        .map_err(ApiError::internal)?;
    let sessions = tables::sessions(pool).await.map_err(ApiError::internal)?;
    let sources = state
        .sources
        .clone()
        .ok_or_else(|| ApiError::unconfigured("the archive is not configured"))?;
    let cache = state.cache_dir.clone();
    read_alone(move || {
        let quotes = vec![
            Column::Price(PriceField::Bid),
            Column::Price(PriceField::Ask),
        ];
        let day = open_day(&sources, cache, underlying, date, quotes);
        let day = day.map_err(|error| day_refused(&error))?;
        let day = day.ok_or_else(ApiError::not_found)?;
        tracing::info!(%date, underlying = underlying.name(), bytes = day.heap_bytes(), "replay iv: the day's quotes are read");
        let pricing = Pricing {
            rates: &rates,
            sessions: &sessions,
        };
        Ok(view(day, &pricing))
    })
    .await?
}

pub(crate) async fn read_alone<T: Send + 'static>(
    read: impl FnOnce() -> T + Send + 'static,
) -> Result<T, ApiError> {
    let turn = Arc::clone(&IV_READS)
        .acquire_owned()
        .await
        .map_err(ApiError::internal)?;
    tokio::task::spawn_blocking(move || {
        let read = read();
        drop(turn);
        read
    })
    .await
    .map_err(ApiError::internal)
}

fn option_key(day: &DayColumns, of: &Of) -> Option<InstrumentKey> {
    let Of::Option { side, strike } = *of else {
        return None;
    };
    let underlying = day.underlying();
    exchange_of(UnderlyingKind::Index, underlying.name())?;
    key_of_option(underlying.name(), day.expiry_date(), strike, side).ok()
}

pub(super) fn named(mut answer: Value, day: &ReplayDay, of: Option<&Of>) -> Value {
    let key = match (day, of) {
        (ReplayDay::Chain(day), Some(of)) => option_key(day, of),
        (ReplayDay::Stock(day), None) => spot_key(day.symbol(), MatrixKind::Stocks).ok(),
        _ => None,
    };
    if let Some(key) = key {
        answer["key"] = json!(key.to_string());
    }
    answer
}

#[cfg(test)]
#[path = "../../../../../tests/unit/app/http/replays/iv.rs"]
mod tests;
