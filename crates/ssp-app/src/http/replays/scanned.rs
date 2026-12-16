use crate::db::source_days;
use crate::http::AppState;
use crate::http::error::ApiError;
use ssp_core::archive::layout::{Underlying, chain_day_files};
use ssp_core::registry::register::source_of;
use ssp_core::scan::{ScanIndex, ScanState};
use std::sync::Arc;
use time::Date;

pub(crate) fn scan_read(state: &AppState) -> Result<Arc<ScanIndex>, ApiError> {
    let scans = state.catalogues.scans();
    let read = scans.filter(|scans| !scans.is_unread());
    read.ok_or_else(ApiError::scan_unread)
}

pub(crate) async fn scan_holding(
    state: &AppState,
    watched: &str,
    date: Date,
    source: &str,
) -> Result<(), ApiError> {
    let scans = scan_read(state)?;
    match scans.state(date, source) {
        None => Err(ApiError::awaiting_scan(watched, date)),
        Some((_, ScanState::Accepted)) => Ok(()),
        Some((_, refused)) => {
            let reason = source_days::reason(state.pool()?, date, source)
                .await
                .map_err(ApiError::internal)?;
            Err(ApiError::source_refused(watched, date, refused, reason))
        }
    }
}

pub(crate) async fn chain_scanned(
    state: &AppState,
    underlying: Underlying,
    date: Date,
) -> Result<bool, ApiError> {
    let Some(sources) = &state.sources else {
        return Ok(false);
    };
    let listed = chain_day_files(&sources.archive, underlying, date);
    if !matches!(listed, Ok(Some(_))) {
        return Ok(false);
    }
    let source = source_of(underlying);
    scan_holding(state, underlying.name(), date, &source).await?;
    Ok(true)
}
