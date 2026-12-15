use super::counted::{Counted, counted};
use super::days::series;
use super::joint::RunFiles;
use super::positions::{Books, Positions, positions};
use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::results::ResultsError;
use crate::results::daily::DAILY_FILE;
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::json::read_json;
use crate::results::path::{PATH_FILE, Stretch};
use crate::results::table::read_table;
use crate::results::trades::{TRADES_FILE, Trade};
use crate::results::view::{VIEW_FILE, ViewDay, ViewRecord, ViewTrade};
use crate::spec::document::{Document, StrategyType};
use crate::spec::read_alone::read_alone;
use std::path::Path;

#[derive(Debug, thiserror::Error)]
pub enum StoredError {
    #[error(transparent)]
    Results(#[from] ResultsError),
    #[error("the run's strategy document cannot be read, so its books are not known")]
    Document,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StoredView {
    pub days: Vec<ViewDay>,
    pub positions: Positions,
    pub slippage_pct_set: bool,
}

fn document_of(run: &Path) -> Result<Document, StoredError> {
    let record: RunRecord = read_json(&run.join(RUN_FILE))?;
    read_alone(&record.document.to_string())
        .document
        .ok_or(StoredError::Document)
}

pub fn stored_books(run: &Path) -> Result<Books, StoredError> {
    Ok(Books::of(&document_of(run)?))
}

pub fn stored_view(run: &Path, view: &Path) -> Result<StoredView, StoredError> {
    let document = document_of(run)?;
    let fills: Vec<Fill> = read_table(&run.join(FILLS_FILE))?;
    let kept: Vec<Trade> = read_table(&run.join(TRADES_FILE))?;
    let walked = run.join(PATH_FILE);
    let path: Vec<Stretch> = match walked.exists() {
        true => read_table(&walked)?,
        false => Vec::new(),
    };
    let days: Vec<ViewDay> = read_table(&view.join(DAILY_FILE))?;
    let trades: Vec<ViewTrade> = read_table(&view.join(TRADES_FILE))?;
    let record: ViewRecord = read_json(&view.join(VIEW_FILE))?;
    let files = RunFiles {
        fills: &fills,
        trades: &kept,
        path: &path,
        intraday: document.strategy_type == StrategyType::Intraday,
    };
    let positions = positions(&trades, &Books::of(&document), &files);
    Ok(StoredView {
        days,
        positions,
        slippage_pct_set: record.settings.slippage_pct_ppb.is_some(),
    })
}

pub fn counted_view(view: &StoredView) -> Counted {
    counted(&series(&view.days), &view.positions, view.slippage_pct_set)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/stored.rs"]
mod tests;
