use crate::http::AppState;
use crate::http::error::ApiError;
use ssp_core::archive::layout::{Underlying, chain_day_files};
use ssp_core::registry::register::source_of;
use ssp_core::registry::table::Registry;
use std::sync::Arc;
use time::Date;

pub(crate) fn registry_read(state: &AppState) -> Result<Arc<Registry>, ApiError> {
    let registry = state.catalogues.registry();
    let read = registry.filter(|registry| registry.keys().next().is_some());
    read.ok_or_else(ApiError::registry_unread)
}

pub(crate) fn registry_holding(
    state: &AppState,
    watched: &str,
    date: Date,
    source: &str,
) -> Result<Arc<Registry>, ApiError> {
    let registry = registry_read(state)?;
    if !registry.is_registered(date, source) {
        return Err(ApiError::awaiting_registration(watched, date));
    }
    Ok(registry)
}

pub(crate) fn chain_registered(
    state: &AppState,
    underlying: Underlying,
    date: Date,
) -> Result<Option<Arc<Registry>>, ApiError> {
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
