use super::candle::{CandleRun, Survey, sale_ticks, surveyed};
use super::candle_bars::DayBars;
use super::candle_run::{candle_timeframe, reads_volume};
use super::days::{Simulated, Wave};
use super::input::{Extras, Progress, RunError, RunInput};
use super::session::RunDays;
use super::vix::{VixSource, reads_india_vix_file};
use super::walk::{Feed, walk_wave};
use crate::archive::layout::Underlying;
use crate::candles::calendar::stock_days;
use crate::candles::path::PathOrder;
use crate::candles::path_day::FrameGrid;
use crate::candles::path_source::PathSource;
use crate::candles::stock_source::{StockNeeds, StockSource};
use crate::clock::sources::SourceDays;
use crate::clock::{Clock, ClockError, Opens};
use crate::spec::document::{Document, Instrument};
use crate::spec::series::BarTimeframe;
use crate::tables::SessionRow;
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
    pub(super) fn chain(&self) -> Option<&PathSource> {
        match self {
            Self::Index(source) => Some(source),
            Self::Stock(source) => source.chain(),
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

pub(super) fn simulate_stock(
    input: &RunInput<'_>,
    (document, symbol): (&Document, &str),
    (candles, entries_end): (&CandleRun<'_>, Option<u64>),
    extras: &Extras<'_>,
    (progress, stop): (&mut dyn FnMut(&Progress), &AtomicBool),
) -> Result<(StockSource, Simulated, Survey), RunError> {
    let source = stock_walker(input, (document, symbol), candles)?;
    let range = (input.fields.date_from, input.fields.date_to);
    let mut days = stock_run_days(candles.root, (document, symbol), range)?;
    let survey = stock_survey(&source, &mut days, stop)?;
    let ticks = sale_ticks(candles, document, &days.run_dates(), input.tables.ticks)?;
    let wave = Wave {
        documents: std::slice::from_ref(document),
        in_run: None,
        risk_free_rates: extras.risk_free_rates,
        market_rows: extras.market_rows,
        minute_rows: &[],
        threads: 1,
        keep_equity: true,
        entries_end: std::slice::from_ref(&entries_end),
        ticks: ticks.as_ref(),
    };
    let feed = Feed {
        clock: Clock::new(source.clone(), days.run_dates()),
        vix: VixSource::Own,
        named: Vec::new(),
        model: input.fields.fill_model.on_candles(candles.slippage_paise)?,
        days,
        candle: None,
    };
    let mut simulated = walk_wave(input, &wave, feed, progress, stop)?;
    Ok((source, simulated.swap_remove(0), survey))
}

pub(super) fn stock_walker(
    input: &RunInput<'_>,
    (document, symbol): (&Document, &str),
    candles: &CandleRun<'_>,
) -> Result<StockSource, RunError> {
    let walked = (input.fields.bar_timeframe, input.tables.sessions);
    stock_walker_on((document, symbol), candles, walked)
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
        .with_traded(traded)
        .with_vix(reads_india_vix_file(document))
        .with_chain(|chain| {
            chain
                .at(timeframe)
                .with_sessions(sessions)
                .with_iv(candles.iv)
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
    if needs.options && Underlying::from_name(symbol).is_none() {
        return Err(RunError::Unsupported(format!(
            "{symbol}'s options have no registry key: SID-5 keys a stock option by a symbol of capital letters and digits"
        )));
    }
    StockSource::new(root.to_path_buf(), symbol, order, needs).ok_or_else(|| {
        RunError::Unsupported(format!("{symbol} has no exchange classified for a stock"))
    })
}

fn needs_of(document: &Document) -> StockNeeds {
    let held =
        |wanted: fn(&Instrument) -> bool| document.every_leg().any(|leg| wanted(&leg.instrument));
    StockNeeds {
        equity: held(|instrument| *instrument == Instrument::Equity),
        futures: held(|instrument| matches!(instrument, Instrument::Future { .. })),
        options: held(|instrument| matches!(instrument, Instrument::Option { .. })),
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
