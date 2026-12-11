use crate::http::AppState;
use crate::http::error::ApiError;
use ssp_core::archive::layout::{Underlying, list_chain_days};
use ssp_core::candles::calendar::{chain_underlyings, index_days};
use ssp_core::catalogue::build::Query;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use time::Date;

pub(crate) fn minute_dates(root: &Path, name: &str) -> BTreeSet<Date> {
    let calendar = index_days(root, name).map(|calendar| calendar.days);
    let chain = calendar
        .unwrap_or_default()
        .into_iter()
        .filter(|day| day.chain);
    chain.map(|day| day.date).collect()
}

pub(crate) fn second_dates(archive: Option<&Path>, name: &str) -> BTreeSet<Date> {
    let (Some(archive), Some(underlying)) = (archive, Underlying::from_name(name)) else {
        return BTreeSet::new();
    };
    let listed = list_chain_days(archive, Some(underlying)).map(|listing| listing.days);
    listed
        .unwrap_or_default()
        .iter()
        .map(|files| files.date)
        .collect()
}

fn minute_underlyings(root: &Path, query: &Query) -> Vec<String> {
    let names = chain_underlyings(root).into_iter();
    let held = |name: &String| {
        minute_dates(root, name)
            .into_iter()
            .any(|date| query.holds(date))
    };
    names.filter(held).collect()
}

pub(crate) async fn listed_minutes(
    state: &AppState,
    query: Query,
) -> Result<Vec<String>, ApiError> {
    let Some(root) = state.candles_dir.clone() else {
        return Ok(Vec::new());
    };
    tokio::task::spawn_blocking(move || minute_underlyings(&root, &query))
        .await
        .map_err(ApiError::internal)
}

pub(crate) fn archive_of(state: &AppState) -> Option<PathBuf> {
    state
        .sources
        .as_ref()
        .map(|sources| sources.archive.clone())
}
