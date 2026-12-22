use crate::http::run_files::RunFiles;
use serde_json::{Value, json};
use ssp_core::backtest::record::ANALYSIS_DIR;
use ssp_core::metrics::counted::{TradeUnit, is_counted, recounted};
use ssp_core::metrics::positions::Books;
use ssp_core::metrics::positions::numbered;
use ssp_core::metrics::stored::{StoredParts, counted_view, stored_view, stored_view_of};
use ssp_core::metrics::trades::{net_metrics, trade_metrics};
use ssp_core::results::positions::POSITIONS_FILE;
use ssp_core::results::table::write_table;
use ssp_core::results::view::{VIEW_DIR, ViewTrade};
use std::collections::BTreeMap;
use std::path::Path;

fn parts_of<'f>(files: &'f RunFiles<'_>) -> Result<StoredParts<'f>, String> {
    Ok(StoredParts {
        document: files.document()?,
        fills: files.kept_fills().as_ref().map_err(Clone::clone)?,
        days: files.kept_view_days().clone()?,
        trades: files.kept_view_trades().as_ref().map_err(Clone::clone)?,
    })
}

pub(crate) fn by_position(files: &RunFiles<'_>, stored: Value) -> Value {
    if is_counted(&stored) {
        return stored;
    }
    let opened = files.opened;
    let view = opened.view_file("");
    let read = parts_of(files)
        .and_then(|parts| {
            stored_view_of(&opened.folder, &view, parts).map_err(|error| error.to_string())
        })
        .and_then(|view| recounted(&stored, &counted_view(&view)).map_err(|e| e.to_string()));
    match read {
        Ok(read) => read,
        Err(error) => {
            tracing::warn!("results: a view kept by legs stays by legs: {error}");
            stored
        }
    }
}

pub(crate) fn positions_of(
    books: Result<&Books, String>,
    trades: &[ViewTrade],
) -> Option<BTreeMap<u32, u32>> {
    let books = match books {
        Ok(books) => books,
        Err(error) => {
            tracing::warn!("results: the trades are listed without positions: {error}");
            return None;
        }
    };
    let numbers = numbered(trades, books);
    let ids = trades.iter().map(|viewed| viewed.trade.trade_id);
    Some(ids.zip(numbers).collect())
}

pub(crate) fn with_position(mut row: Value, position: Option<u32>) -> Value {
    if let Value::Object(fields) = &mut row {
        fields.insert("position".to_string(), json!(position));
    }
    row
}

pub(crate) fn shown_figures(shown: &[ViewTrade], positions: Option<&BTreeMap<u32, u32>>) -> Value {
    let legs = shown.len();
    let Some(positions) = positions else {
        let by_leg = trade_metrics(shown);
        return json!({
            "trades": by_leg.trades,
            "legs": legs,
            "trades_counted": TradeUnit::Legs,
            "win_rate": by_leg.win_rate,
            "avg_win": by_leg.avg_win,
            "avg_loss": by_leg.avg_loss,
        });
    };
    let mut nets: BTreeMap<u32, Option<i128>> = BTreeMap::new();
    for viewed in shown {
        let trade = &viewed.trade;
        let position = positions.get(&trade.trade_id).copied().unwrap_or(0);
        let net = nets.entry(position).or_insert(Some(0));
        *net = net
            .zip(trade.net_pnl)
            .and_then(|(sum, part)| sum.checked_add(part));
    }
    let by_position = net_metrics(nets.into_values().collect());
    json!({
        "trades": by_position.trades,
        "legs": legs,
        "trades_counted": TradeUnit::Positions,
        "win_rate": by_position.win_rate,
        "avg_win": by_position.avg_win,
        "avg_loss": by_position.avg_loss,
    })
}

pub(crate) fn keep_positions(run: &Path, view: &str) {
    let folder = run.join(ANALYSIS_DIR).join(view).join(VIEW_DIR);
    let kept = folder.join(POSITIONS_FILE);
    if kept.exists() || !folder.exists() {
        return;
    }
    let partial = folder.join(format!(".{POSITIONS_FILE}.partial"));
    let written = stored_view(run, &folder)
        .map_err(|error| error.to_string())
        .and_then(|view| write_table(&partial, &view.positions.rows).map_err(|e| e.to_string()))
        .and_then(|()| std::fs::rename(&partial, &kept).map_err(|e| e.to_string()));
    if let Err(error) = written {
        tracing::warn!("analysis: the view {view} is analysed by legs: {error}");
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/http/positions.rs"]
mod tests;
