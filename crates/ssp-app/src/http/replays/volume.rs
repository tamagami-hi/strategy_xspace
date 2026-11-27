use super::day_refused;
use super::iv::read_alone;
use crate::http::AppState;
use crate::http::error::ApiError;
use crate::replay::open_day;
use crate::replay::volume::{VolumeOf, volume_view};
use serde_json::Value;
use ssp_core::archive::chain::columns::{Column, QuantityField};
use ssp_core::archive::layout::Underlying;
use time::Date;

pub(super) async fn volume_series(
    state: &AppState,
    underlying: Underlying,
    date: Date,
    of: VolumeOf,
) -> Result<Value, ApiError> {
    let sources = state
        .sources
        .clone()
        .ok_or_else(|| ApiError::unconfigured("the archive is not configured"))?;
    let cache = state.cache_dir.clone();
    read_alone(move || {
        let volume = vec![Column::Quantity(QuantityField::Volume)];
        let day = open_day(&sources, cache, underlying, date, volume);
        let day = day.map_err(|error| day_refused(&error))?;
        let day = day.ok_or_else(ApiError::not_found)?;
        tracing::info!(%date, underlying = underlying.name(), bytes = day.heap_bytes(), "replay volume: the day's volume is read");
        Ok(volume_view(&day, of))
    })
    .await?
}
