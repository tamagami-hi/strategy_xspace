use super::day_refused;
use crate::db::tables;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::http::replays::registered::registry_holding;
use crate::replay::day::ReplayDay;
use crate::replay::iv::{IvOf, Pricing, iv_view};
use crate::replay::open_day;
use crate::replay::series::Of;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::Underlying;
use ssp_core::registry::key::{Index, Key};
use ssp_core::registry::register::source_of;
use ssp_core::registry::table::Registry;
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
    let source = source_of(underlying);
    let registry = registry_holding(state, underlying.name(), date, &source)?;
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
        Ok(iv_view(day, &registry, of, &pricing))
    })
    .await?
}

pub(super) async fn read_alone<T: Send + 'static>(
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

fn option_id(registry: &Registry, day: &DayColumns, of: &Of) -> Option<u32> {
    let Of::Option { side, strike } = *of else {
        return None;
    };
    registry.id(&Key::IndexOption {
        index: Index::classified(day.underlying())?,
        expiry: day.expiry_date(),
        strike_paise: strike,
        side,
    })
}

pub(super) fn named(
    mut answer: Value,
    registry: Option<&Registry>,
    day: &ReplayDay,
    of: Option<&Of>,
) -> Value {
    let id = registry.and_then(|registry| match (day, of) {
        (ReplayDay::Chain(day), Some(of)) => option_id(registry, day, of),
        (ReplayDay::Stock(day), None) => registry.id(&Key::Stock {
            symbol: day.symbol().to_string(),
        }),
        _ => None,
    });
    if let Some(id) = id {
        answer["security_id"] = json!(id);
    }
    answer
}

#[cfg(test)]
#[path = "../../../../../tests/unit/app/http/replays/iv.rs"]
mod tests;
