use crate::http::AppState;
use crate::http::error::ApiError;
use ssp_core::archive::layout::{Underlying, chain_day_files};
use ssp_core::registry::register::source_of;
use ssp_core::registry::table::Registry;
use time::Date;

pub(crate) fn registry_holding(
    state: &AppState,
    watched: &str,
    date: Date,
    source: &str,
) -> Result<Registry, ApiError> {
    let registry = state.catalogues.registry();
    let holding = registry.filter(|registry| registry.is_registered(date, source));
    holding.ok_or_else(|| ApiError::awaiting_registration(watched, date))
}

pub(crate) fn chain_registered(
    state: &AppState,
    underlying: Underlying,
    date: Date,
) -> Result<Option<Registry>, ApiError> {
    let Some(sources) = &state.sources else {
        return Ok(None);
    };
    let listed = chain_day_files(&sources.archive, underlying, date);
    if !matches!(listed, Ok(Some(_))) {
        return Ok(None);
    }
    let source = source_of(underlying);
    registry_holding(state, underlying.name(), date, &source).map(Some)
}
