use super::day_refused;
use super::iv::read_alone;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::replay::open_day;
use crate::replay::vwap::{VwapAsked, vwap_view};
use serde_json::Value;
use ssp_core::archive::chain::columns::{Column, PriceField, QuantityField};
use ssp_core::archive::layout::Underlying;
use time::Date;

pub(super) async fn vwap_series(
    state: &AppState,
    underlying: Underlying,
    date: Date,
    asked: VwapAsked,
    origin: u64,
) -> Result<Value, ApiError> {
    let sources = state
        .sources
        .clone()
        .ok_or_else(|| ApiError::unconfigured("the archive is not configured"))?;
    let cache = state.cache_dir.clone();
    read_alone(move || {
        let columns = vec![
            Column::Price(PriceField::Ltp),
            Column::Quantity(QuantityField::Volume),
        ];
        let day = open_day(&sources, cache, underlying, date, columns);
        let day = day.map_err(|error| day_refused(&error))?;
        let day = day.ok_or_else(ApiError::not_found)?;
        tracing::info!(%date, underlying = underlying.name(), bytes = day.heap_bytes(), "replay vwap: the day's last prices and volume are read");
        Ok(vwap_view(&day, asked, origin))
    })
    .await?
}
