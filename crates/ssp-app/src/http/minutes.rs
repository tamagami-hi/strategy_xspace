use crate::http::AppState;
use crate::http::chain_expiries::ChainExpiries;
use crate::http::error::ApiError;
use ssp_core::archive::layout::{Underlying, list_chain_days};
use ssp_core::candles::calendar::{chain_underlyings, index_days};
use ssp_core::catalogue::build::Query;
use ssp_core::exchange::UnderlyingKind;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use time::Date;

#[derive(Debug, Default)]
pub(crate) struct MinuteDays {
    pub chain: BTreeSet<Date>,
    pub held: BTreeSet<Date>,
    pub unreadable: Vec<String>,
    pub expiries: BTreeMap<Date, Date>,
}

impl MinuteDays {
    pub(crate) fn with_expiries(
        self,
        (root, name): (&Path, &str),
        seconds: &BTreeSet<Date>,
        kept: &ChainExpiries,
    ) -> Self {
        let only: Vec<Date> = self.chain.difference(seconds).copied().collect();
        let expiries = kept.of(root, UnderlyingKind::Index, name, &only);
        Self { expiries, ..self }
    }
}

pub(crate) fn minute_days(root: &Path, name: &str) -> MinuteDays {
    let calendar = index_days(root, name).unwrap_or_default();
    let unreadable = calendar
        .unreadable
        .iter()
        .map(|folder| folder.display().to_string())
        .collect();
    let chain = calendar.days.iter().filter(|day| day.chain);
    MinuteDays {
        chain: chain.map(|day| day.date).collect(),
        held: calendar.days.iter().map(|day| day.date).collect(),
        unreadable,
        expiries: BTreeMap::new(),
    }
}

pub(crate) fn minute_dates(root: &Path, name: &str) -> BTreeSet<Date> {
    minute_days(root, name).chain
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
