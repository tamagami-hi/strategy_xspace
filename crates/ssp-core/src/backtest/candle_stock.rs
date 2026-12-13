use super::candle::{CandleRun, missing_ids};
use super::days::{Simulated, Wave};
use super::input::{Extras, LeftOut, Progress, RunError, RunInput};
use super::session::RunDays;
use super::vix::VixSource;
use super::walk::{Feed, walk_wave};
use crate::archive::matrix::header::MAX_FUTURES;
use crate::candles::calendar::stock_days;
use crate::candles::path::PathOrder;
use crate::candles::path_day::FrameGrid;
use crate::candles::path_source::PathSource;
use crate::candles::stock_matrix::StockMinutes;
use crate::candles::stock_source::{StockNeeds, StockSource};
use crate::clock::Clock;
use crate::registry::key::Key;
use crate::registry::table::Registry;
use crate::results::daily::DayStatus;
use crate::spec::document::{Document, Instrument};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use time::Date;

#[derive(Debug, Clone)]
pub(super) enum Walker {
    Index(PathSource),
    Stock(StockSource),
}

impl Walker {
    pub(super) fn grid(&self) -> FrameGrid {
        match self {
            Self::Index(source) => source.grid(),
            Self::Stock(source) => source.grid(),
        }
    }
}

pub(super) fn simulate_stock(
    input: &RunInput<'_>,
    (document, symbol): (&Document, &str),
    (candles, entries_end): (&CandleRun<'_>, Option<u64>),
    extras: &Extras<'_>,
    (progress, stop): (&mut dyn FnMut(&Progress), &AtomicBool),
) -> Result<(StockSource, Simulated), RunError> {
    let source = stock_source(candles.root, symbol, candles.path, document)?;
    let range = (input.fields.date_from, input.fields.date_to);
    let mut days = stock_run_days(candles.root, (document, symbol), range)?;
    stock_survey(&source, (&mut days, input.registry), stop)?;
    let wave = Wave {
        documents: std::slice::from_ref(document),
        in_run: None,
        risk_free_rates: extras.risk_free_rates,
        market_rows: extras.market_rows,
        minute_rows: &[],
        threads: 1,
        keep_equity: true,
        entries_end: std::slice::from_ref(&entries_end),
    };
    let feed = Feed {
        clock: Clock::new(source.clone(), days.run_dates()),
        vix: VixSource::Own,
        named: Vec::new(),
        model: input.fields.fill_model.on_candles(candles.slippage_paise)?,
        days,
    };
    let mut simulated = walk_wave(input, &wave, feed, progress, stop)?;
    Ok((source, simulated.swap_remove(0)))
}

fn stock_source(
    root: &Path,
    symbol: &str,
    order: PathOrder,
    document: &Document,
) -> Result<StockSource, RunError> {
    StockSource::new(root.to_path_buf(), symbol, order, needs_of(document)).ok_or_else(|| {
        RunError::Unsupported(format!("{symbol} has no exchange classified for a stock"))
    })
}

fn needs_of(document: &Document) -> StockNeeds {
    let held =
        |wanted: fn(&Instrument) -> bool| document.every_leg().any(|leg| wanted(&leg.instrument));
    StockNeeds {
        equity: held(|instrument| *instrument == Instrument::Equity),
        futures: held(|instrument| matches!(instrument, Instrument::Future { .. })),
    }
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
        .filter(|day| (needs.equity && day.spot) || (needs.futures && day.futures))
        .map(|day| day.date)
        .collect())
}

fn stock_run_days(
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

fn stock_survey(
    source: &StockSource,
    (days, registry): (&mut RunDays, &Registry),
    stop: &AtomicBool,
) -> Result<(), RunError> {
    for date in days.run_dates() {
        if stop.load(Ordering::Relaxed) {
            return Err(RunError::Stopped);
        }
        let Ok(minutes) = source.minutes(date) else {
            continue;
        };
        if let Some(detail) = unregistered(registry, source.symbol(), &minutes) {
            let left = LeftOut::new(date, DayStatus::NoData, detail);
            days.left_out.insert(date, left);
        }
    }
    Ok(())
}

fn unregistered(registry: &Registry, symbol: &str, minutes: &StockMinutes) -> Option<String> {
    let symbol = symbol.to_string();
    let equity = minutes.equity.as_ref().map(|_| Key::Stock {
        symbol: symbol.clone(),
    });
    let futures = minutes
        .futures
        .iter()
        .take(MAX_FUTURES)
        .map(|(expiry, _)| Key::StockFuture {
            symbol: symbol.clone(),
            expiry: *expiry,
        });
    let keys: Vec<Key> = equity.into_iter().chain(futures).collect();
    missing_ids(registry, &keys)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_stocks.rs"]
mod tests;
