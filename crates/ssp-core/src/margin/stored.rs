use super::day::MarginDay;
use super::rows::{MARGIN_FILE, MarginRecord, MarginRow, RECORD_FILE, STORED_DAYS};
use crate::exposure::step::{StepError, published};
use crate::exposure::stored::{StoredError, StoredView};
use crate::results::json::write_json;
use crate::results::table::{read_table, write_table};
use crate::results::trades::{TRADES_FILE, Trade};
use crate::results::view::{VIEW_DIR, ViewTrade};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::Path;

pub fn read_view(run: &Path, view: &Path) -> Result<StoredView, StoredError> {
    let stored = StoredView::read(run, view)?;
    let trades: Vec<ViewTrade> = read_table(&view.join(TRADES_FILE))?;
    let mut trades: Vec<Trade> = trades.into_iter().map(|kept| kept.trade).collect();
    trades.extend(beside_lost_days(&stored, &trades));
    Ok(StoredView { trades, ..stored })
}

fn beside_lost_days(stored: &StoredView, shown: &[Trade]) -> Vec<Trade> {
    if !stored.days.iter().any(|viewed| viewed.day.is_lost()) {
        return Vec::new();
    }
    let shown: BTreeSet<u32> = shown.iter().map(|trade| trade.trade_id).collect();
    let trades = stored.trades.iter();
    trades
        .filter(|trade| !shown.contains(&trade.trade_id))
        .cloned()
        .collect()
}

pub fn write_days(
    view: &Path,
    output: &Path,
    record: &MarginRecord,
    days: &[MarginDay],
    stored: &Value,
) -> Result<(), StepError> {
    let rows: Vec<MarginRow> = days.iter().map(MarginRow::from).collect();
    published(view, output, |folder| {
        write_table(&folder.join(MARGIN_FILE), &rows)?;
        write_json(&folder.join(RECORD_FILE), record)?;
        write_json(&folder.join(STORED_DAYS), stored)
    })
    .inspect_err(|_| remove_partial(output))
}

fn remove_partial(output: &Path) {
    let partial = output.join(format!(".{VIEW_DIR}.partial"));
    if !partial.exists() {
        return;
    }
    if let Err(error) = std::fs::remove_dir_all(&partial) {
        tracing::warn!("margin: {} was not removed: {error}", partial.display());
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/stored.rs"]
mod tests;
