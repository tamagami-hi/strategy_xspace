use crate::archive::chain::columns::Column;
use crate::archive::chain::day::DayColumns;
use crate::archive::chain::once::{ReadDay, open_day};
use crate::archive::chain::plan::files_of_day;
use crate::archive::layout::{MatrixKind, Underlying};
use crate::archive::matrix::day::MatrixDay;
use crate::archive::matrix::once::open_matrix_day;
use crate::archive::matrix::plan::matrix_files_of_day;
use crate::candles::built::Built;
use crate::candles::cells::CandleCells;
use crate::candles::delta::CandleDelta;
use crate::candles::iv::CandleIv;
use crate::candles::minutes::CandleMinutes;
use crate::candles::path_source::Walked;
use crate::candles::share_scale::DayScale;
use crate::candles::stock_source::Settlement;
use crate::candles::stock_traded::StockTraded;
use crate::candles::stock_vix::CandleVix;
use crate::clock::{ClockError, Opens, within_budget};
use std::path::PathBuf;
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChainSource {
    pub underlying: Underlying,
    pub columns: Vec<Column>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MatrixSource {
    pub kind: MatrixKind,
    pub symbols: Vec<String>,
    pub columns: Vec<Column>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Sources {
    pub archive: PathBuf,
    pub chain: Option<ChainSource>,
    pub matrices: Vec<MatrixSource>,
    pub day_budget_bytes: usize,
}

pub type Spots = Vec<(u64, Option<i64>)>;

#[derive(Debug)]
pub struct SourceDays {
    date: Date,
    chain: Option<DayColumns>,
    matrices: Vec<MatrixDay>,
    from_store: bool,
    candle_iv: Option<CandleIv>,
    candle_delta: Option<CandleDelta>,
    candle_minutes: Option<CandleMinutes>,
    stock_traded: Option<StockTraded>,
    spot_unread: Option<String>,
    chain_unread: Option<String>,
    settlement: Option<Settlement>,
    candle_vix: Option<CandleVix>,
    walked: Option<Walked>,
    built: Option<Built>,
    candle_cells: Option<CandleCells>,
    share_scale: Option<DayScale>,
}

impl SourceDays {
    pub(crate) fn new(date: Date, chain: Option<DayColumns>, matrices: Vec<MatrixDay>) -> Self {
        Self {
            date,
            chain,
            matrices,
            from_store: false,
            candle_iv: None,
            candle_delta: None,
            candle_minutes: None,
            stock_traded: None,
            spot_unread: None,
            chain_unread: None,
            settlement: None,
            candle_vix: None,
            walked: None,
            built: None,
            candle_cells: None,
            share_scale: None,
        }
    }

    pub(crate) fn with_store(self, from_store: bool) -> Self {
        Self { from_store, ..self }
    }

    pub fn with_candle_cells(self, cells: CandleCells) -> Self {
        Self {
            candle_cells: Some(cells),
            ..self
        }
    }

    pub fn candle_cells(&self) -> Option<&CandleCells> {
        self.candle_cells.as_ref()
    }

    pub fn with_candle_iv(self, iv: CandleIv) -> Self {
        Self {
            candle_iv: Some(iv),
            ..self
        }
    }

    pub fn candle_iv(&self) -> Option<&CandleIv> {
        self.candle_iv.as_ref()
    }

    pub fn with_candle_delta(self, delta: CandleDelta) -> Self {
        Self {
            candle_delta: Some(delta),
            ..self
        }
    }

    pub fn candle_delta(&self) -> Option<&CandleDelta> {
        self.candle_delta.as_ref()
    }

    pub fn with_candle_minutes(self, minutes: CandleMinutes) -> Self {
        Self {
            candle_minutes: Some(minutes),
            ..self
        }
    }

    pub fn candle_minutes(&self) -> Option<&CandleMinutes> {
        self.candle_minutes.as_ref()
    }

    pub fn with_stock_traded(self, traded: StockTraded) -> Self {
        Self {
            stock_traded: Some(traded),
            ..self
        }
    }

    pub fn stock_traded(&self) -> Option<&StockTraded> {
        self.stock_traded.as_ref()
    }

    pub fn with_spot_unread(self, spot_unread: Option<String>) -> Self {
        Self {
            spot_unread,
            ..self
        }
    }

    pub fn spot_unread(&self) -> Option<&str> {
        self.spot_unread.as_deref()
    }

    pub fn with_chain_unread(self, chain_unread: Option<String>) -> Self {
        Self {
            chain_unread,
            ..self
        }
    }

    pub fn chain_unread(&self) -> Option<&str> {
        self.chain_unread.as_deref()
    }

    pub fn with_settlement(self, settlement: Option<Settlement>) -> Self {
        Self { settlement, ..self }
    }

    pub fn settlement(&self) -> Option<&Settlement> {
        self.settlement.as_ref()
    }

    pub fn with_candle_vix(self, vix: CandleVix) -> Self {
        Self {
            candle_vix: Some(vix),
            ..self
        }
    }

    pub fn candle_vix(&self) -> Option<&CandleVix> {
        self.candle_vix.as_ref()
    }

    pub fn with_walked(self, walked: Walked) -> Self {
        Self {
            walked: Some(walked),
            ..self
        }
    }

    pub fn walked(&self) -> Option<Walked> {
        self.walked
    }

    pub fn with_built(self, built: Built) -> Self {
        Self {
            built: Some(built),
            ..self
        }
    }

    pub fn built(&self) -> Option<&Built> {
        self.built.as_ref()
    }

    pub fn with_share_scale(self, share_scale: Option<DayScale>) -> Self {
        Self {
            share_scale,
            ..self
        }
    }

    pub fn share_scale(&self) -> Option<DayScale> {
        self.share_scale
    }

    pub fn is_from_store(&self) -> bool {
        self.from_store
    }

    pub fn date(&self) -> Date {
        self.date
    }

    pub fn chain(&self) -> Option<&DayColumns> {
        self.chain.as_ref()
    }

    pub fn matrices(&self) -> &[MatrixDay] {
        &self.matrices
    }

    pub fn matrix(&self, kind: MatrixKind) -> Option<&MatrixDay> {
        self.matrices.iter().find(|day| day.kind() == kind)
    }

    pub fn heap_bytes(&self) -> usize {
        self.chain.as_ref().map_or(0, DayColumns::heap_bytes)
            + self
                .matrices
                .iter()
                .map(MatrixDay::heap_bytes)
                .sum::<usize>()
            + self.candle_iv.as_ref().map_or(0, CandleIv::heap_bytes)
            + self
                .candle_delta
                .as_ref()
                .map_or(0, CandleDelta::heap_bytes)
            + self
                .candle_minutes
                .as_ref()
                .map_or(0, CandleMinutes::heap_bytes)
            + self
                .stock_traded
                .as_ref()
                .map_or(0, StockTraded::heap_bytes)
            + self.spot_unread.as_ref().map_or(0, String::capacity)
            + self.chain_unread.as_ref().map_or(0, String::capacity)
            + self.candle_vix.as_ref().map_or(0, CandleVix::heap_bytes)
            + self.built.as_ref().map_or(0, Built::heap_bytes)
    }
}

impl Opens for Sources {
    type Day = SourceDays;

    fn open(&self, date: Date) -> Result<SourceDays, ClockError> {
        let chain = match &self.chain {
            Some(source) => Some(open_day(
                files_of_day(&self.archive, source.underlying, date)?,
                &source.columns,
                self.day_budget_bytes,
            )?),
            None => None,
        };
        let mut bytes = chain.as_ref().map_or(0, ReadDay::heap_bytes);
        let mut matrices = Vec::with_capacity(self.matrices.len());
        for source in &self.matrices {
            let files = matrix_files_of_day(&self.archive, source.kind, date)?;
            let room = self.day_budget_bytes.saturating_sub(bytes);
            let read = open_matrix_day(files, &source.symbols, &source.columns, room)?;
            bytes += read.heap_bytes();
            matrices.push(read);
        }
        within_budget(bytes, self.day_budget_bytes)?;
        let chain = match chain {
            Some(plan) => Some(plan.build()?),
            None => None,
        };
        let mut built = Vec::with_capacity(matrices.len());
        for plan in matrices {
            built.push(plan.build()?);
        }
        Ok(SourceDays {
            date,
            chain,
            matrices: built,
            from_store: false,
            candle_iv: None,
            candle_delta: None,
            candle_minutes: None,
            stock_traded: None,
            spot_unread: None,
            chain_unread: None,
            settlement: None,
            candle_vix: None,
            walked: None,
            built: None,
            candle_cells: None,
            share_scale: None,
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/clock/sources.rs"]
mod tests;
