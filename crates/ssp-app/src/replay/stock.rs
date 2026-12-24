use crate::replay::grid::MILLIS;
use crate::replay::series::Refused;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{Column, PriceField, QuantityField};
use ssp_core::archive::layout::{MatrixKind, matrix_day_files};
use ssp_core::archive::matrix::columns::Leg;
use ssp_core::archive::matrix::day::MatrixDay;
use ssp_core::backtest::input::DAY_BUDGET_BYTES;
use ssp_core::clock::sources::{MatrixSource, SourceDays, Sources};
use ssp_core::clock::{ClockError, Opens};
use ssp_core::store::day_source::{StoreAccess, StoredSources};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::Date;

pub const STOCKS: MatrixKind = MatrixKind::Stocks;
pub const ONLY_ITS_SPOT: Refused = (
    "of",
    "spot: a stock's day has no option chain and no India VIX",
);
const LONGEST_SYMBOL: usize = 40;

#[derive(Debug)]
pub struct StockDay {
    symbol: String,
    row: usize,
    days: Arc<SourceDays>,
}

fn stocks_of(archive: &Path, symbol: &str) -> Sources {
    Sources {
        archive: archive.to_path_buf(),
        chain: None,
        matrices: vec![MatrixSource {
            kind: STOCKS,
            symbols: vec![symbol.to_string()],
            columns: vec![
                Column::Price(PriceField::Ltp),
                Column::Quantity(QuantityField::Volume),
            ],
        }],
        day_budget_bytes: DAY_BUDGET_BYTES,
    }
}

impl StockDay {
    pub fn open(
        archive: &Path,
        store: Option<(PathBuf, usize)>,
        symbol: &str,
        date: Date,
    ) -> Result<Option<Self>, ClockError> {
        Self::open_from(stocks_of(archive, symbol), store, symbol, date)
    }

    pub fn open_from(
        sources: Sources,
        store: Option<(PathBuf, usize)>,
        symbol: &str,
        date: Date,
    ) -> Result<Option<Self>, ClockError> {
        let named = !symbol.is_empty() && symbol.len() <= LONGEST_SYMBOL;
        let held = matrix_day_files(&sources.archive, STOCKS, date);
        if !named || !matches!(held, Ok(Some(_))) {
            return Ok(None);
        }
        let days = match store {
            Some((cache, limit)) => {
                let store = StoreAccess {
                    cache,
                    limit,
                    allow_untrusted: false,
                };
                StoredSources { sources, store }.open(date)?
            }
            None => sources.open(date)?,
        };
        let matrix = days.matrix(STOCKS).filter(|matrix| !matrix.is_empty());
        let row = matrix.and_then(|matrix| matrix.row_of(symbol).filter(|row| matrix.listed(*row)));
        Ok(row.map(|row| Self {
            symbol: symbol.to_string(),
            row,
            days: Arc::new(days),
        }))
    }

    pub fn symbol(&self) -> &str {
        &self.symbol
    }

    pub fn row(&self) -> usize {
        self.row
    }

    pub fn days(&self) -> Arc<SourceDays> {
        Arc::clone(&self.days)
    }

    fn matrix(&self) -> Option<&MatrixDay> {
        self.days.matrix(STOCKS)
    }

    pub fn seconds(&self) -> Vec<u64> {
        self.matrix().map_or_else(Vec::new, |matrix| {
            (0..matrix.len())
                .map(|frame| matrix.second(frame))
                .collect()
        })
    }

    pub fn series(&self, of: &str) -> Result<Value, Refused> {
        if of != "spot" {
            return Err(ONLY_ITS_SPOT);
        }
        let Some(matrix) = self.matrix() else {
            return Ok(json!({ "from_ts": null, "after": [], "value": [] }));
        };
        let first = matrix.second(0);
        let frames = 0..matrix.len();
        let after: Vec<u64> = frames
            .clone()
            .map(|frame| matrix.second(frame) - first)
            .collect();
        let value: Vec<Option<i64>> = frames
            .map(|frame| matrix.price(frame, self.row, Leg::Spot, PriceField::Ltp))
            .collect();
        Ok(json!({ "from_ts": first * MILLIS, "after": after, "value": value }))
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/app/replay/stock.rs"]
mod tests;
