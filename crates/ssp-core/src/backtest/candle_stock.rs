use super::candle::{CandleRun, Survey, surveyed};
use super::candle_bars::DayBars;
use super::candle_run::{candle_timeframe, reads_volume};
use super::input::RunError;
use super::matrix::{expression_sources, trades_options};
use super::session::RunDays;
use super::splits::reads_derivatives;
use super::vix::reads_india_vix_file;
use crate::candles::calendar::stock_days;
use crate::candles::path::PathOrder;
use crate::candles::path_day::FrameGrid;
use crate::candles::path_source::PathSource;
use crate::candles::share_scale::{ScaleTables, ShareScale};
use crate::candles::stock_source::{StockNeeds, StockSource};
use crate::clock::sources::SourceDays;
use crate::clock::{ClockError, Opens};
use crate::expr::Source;
use crate::spec::document::{BreakoutSource, Document, Entry, Instrument, Underlying};
use crate::spec::series::BarTimeframe;
use crate::splits::StockSplit;
use crate::tables::SessionRow;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Walker {
    Index(PathSource),
    Stock(StockSource),
}

impl Walker {
    pub(super) fn chain(&self) -> Option<&PathSource> {
        match self {
            Self::Index(source) => Some(source),
            Self::Stock(source) => source.chain(),
        }
    }

    pub(super) fn with_share(self, share: Option<ShareScale>) -> Self {
        match self {
            Self::Index(source) => Self::Index(source),
            Self::Stock(source) => Self::Stock(source.with_share(share)),
        }
    }

    pub(super) fn grid(&self) -> FrameGrid {
        match self {
            Self::Index(source) => source.grid(),
            Self::Stock(source) => source.grid(),
        }
    }
}

impl Opens for Walker {
    type Day = SourceDays;

    fn open(&self, date: Date) -> Result<SourceDays, ClockError> {
        match self {
            Self::Index(source) => source.open(date),
            Self::Stock(source) => source.open(date),
        }
    }
}

pub(super) fn share_scale(
    root: &Path,
    document: &Document,
    rows: &[StockSplit],
    tables: ScaleTables<'_>,
) -> Option<ShareScale> {
    let Underlying::Stock { symbol } = &document.underlying else {
        return None;
    };
    ShareScale::of(root, symbol, rows, tables).filter(|_| reads_derivatives(document))
}

pub(super) fn stock_walker_on(
    (document, symbol): (&Document, &str),
    candles: &CandleRun<'_>,
    (bar, sessions): (Option<BarTimeframe>, &[SessionRow]),
) -> Result<StockSource, RunError> {
    let traded = reads_volume(document);
    let timeframe = candle_timeframe(bar)?;
    let sessions: std::sync::Arc<[_]> = sessions.into();
    Ok(stock_source(candles.root, symbol, candles.path, document)?
        .at(timeframe)
        .with_sessions(sessions.clone())
        .with_cash(reads_cash(document))
        .with_traded(traded)
        .with_vix(reads_india_vix_file(document))
        .with_chain(|chain| {
            chain
                .at(timeframe)
                .with_sessions(sessions)
                .with_iv(candles.iv)
                .with_entry_iv(candles.entry_iv)
                .with_delta(candles.reads_fyers_delta(document))
                .with_minutes(traded)
        }))
}

fn stock_source(
    root: &Path,
    symbol: &str,
    order: PathOrder,
    document: &Document,
) -> Result<StockSource, RunError> {
    let needs = needs_of(document);
    StockSource::new(root.to_path_buf(), symbol, order, needs).ok_or_else(|| {
        RunError::Unsupported(format!("{symbol} has no exchange classified for a stock"))
    })
}

pub(super) fn needs_of(document: &Document) -> StockNeeds {
    let held =
        |wanted: fn(&Instrument) -> bool| document.every_leg().any(|leg| wanted(&leg.instrument));
    StockNeeds {
        equity: held(|instrument| *instrument == Instrument::Equity),
        futures: held(|instrument| matches!(instrument, Instrument::Future { .. })),
        options: held(|instrument| matches!(instrument, Instrument::Option { .. })),
    }
}

fn reads_cash(document: &Document) -> bool {
    let a_level = document.every_leg().any(|leg| leg.risk.reads_underlying());
    let breaks_out = matches!(
        &document.entry,
        Entry::RangeBreakout(rule) if rule.source == BreakoutSource::Spot
    );
    let an_expression = expression_sources(document).contains(&Source::Spot);
    (a_level || breaks_out || an_expression) && !trades_options(document)
}

pub fn stock_candle_dates(
    root: &Path,
    document: &Document,
    symbol: &str,
) -> Result<BTreeSet<Date>, RunError> {
    let calendar = stock_days(root, symbol)
        .map_err(|unclassified| RunError::Unsupported(unclassified.to_string()))?;
    let needs = needs_of(document);
    Ok(calendar
        .days
        .iter()
        .filter(|day| {
            (needs.equity && day.spot)
                || (needs.futures && day.futures)
                || (needs.options && day.chain)
        })
        .map(|day| day.date)
        .collect())
}

pub(super) fn stock_run_days(
    root: &Path,
    (document, symbol): (&Document, &str),
    (from, to): (Date, Date),
) -> Result<RunDays, RunError> {
    let held = stock_candle_dates(root, document, symbol)?;
    let dates = held.range(from..=to).copied().collect();
    Ok(RunDays {
        archived_dates: held,
        dates,
        days: BTreeMap::new(),
        left_out: BTreeMap::new(),
    })
}

pub(super) fn stock_survey(
    source: &StockSource,
    days: &mut RunDays,
    stop: &AtomicBool,
) -> Result<Survey, RunError> {
    let mut survey = Survey::default();
    for date in days.run_dates() {
        if stop.load(Ordering::Relaxed) {
            return Err(RunError::Stopped);
        }
        let Some((bars, built)) = surveyed(days, date, source.bar_day(date))? else {
            continue;
        };
        let Some(chain) = surveyed(days, date, source.read_chain(date))? else {
            continue;
        };
        if let Some(day) = &chain {
            survey.expiries.insert(date, day.header.expiry_date);
        }
        let day_bars = match (source.chain(), &chain) {
            (Some(path), Some(day)) => DayBars::of(path, day),
            _ => {
                let starts: Vec<u64> = bars.starts().into_iter().collect();
                DayBars::of_starts(source.grid_on(date), &starts, built)
            }
        };
        if let Some(day_bars) = day_bars {
            survey.bars.insert(date, day_bars);
        }
    }
    Ok(survey)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_stocks.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_stock_volume.rs"]
mod volume_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_stock_bars.rs"]
mod bar_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_stock_vix.rs"]
mod vix_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_stock_crossing.rs"]
mod crossing_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_stock_underlying.rs"]
mod underlying_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_stock_spot.rs"]
mod spot_tests;
