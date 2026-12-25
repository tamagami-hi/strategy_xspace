use super::candle::{CandleRun, Profile, Survey, candle_days, sale_ticks, shared_survey, survey};
use super::candle_bars::with_bar_events;
use super::candle_refusals::refuse_document;
use super::candle_run::{ONE_FRAME, candle_labels, candle_timeframe, minute_reads};
use super::candle_sources::path_source_on;
use super::candle_stock::{Walker, share_scale, stock_run_days, stock_survey, stock_walker_on};
use super::daily::daily_spots;
use super::input::{FillModel, LeftOut, RunError};
use super::scaled_days::{ScaledDays, scale_labels};
use super::session::RunDays;
use super::splits::{BEFORE_SPLIT, Splits};
use crate::candles::daily::DailySpots;
use crate::candles::read::ChainDay;
use crate::candles::replay_day::ReadChain;
use crate::candles::share_scale::{ScaleTables, ShareScale};
use crate::catalogue::object::Reason;
use crate::clock::Opens;
use crate::clock::sources::SourceDays;
use crate::costs::ticks::{SaleTicks, TickRow};
use crate::market_table::minutes::{MinuteRow, Pricing};
use crate::results::events::Event;
use crate::sim::fill::Model;
use crate::spec::document::{Document, Underlying};
use crate::spec::series::BarTimeframe;
use crate::splits::StockSplit;
use crate::tables::{HolidayRow, RiskFreeRateRow, SessionRow};
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::Date;

#[derive(Debug, Clone, Copy)]
pub struct MinuteAsk<'a> {
    pub document: &'a Document,
    pub candles: CandleRun<'a>,
    pub bar: Option<BarTimeframe>,
    pub fill: (FillModel, Option<u64>),
    pub sessions: &'a [SessionRow],
    pub risk_free_rates: &'a [RiskFreeRateRow],
    pub date: Date,
    pub ticks: &'a [TickRow],
    pub holidays: &'a [HolidayRow],
    pub splits: &'a [StockSplit],
}

impl MinuteAsk<'_> {
    fn share_scale(&self) -> Option<ShareScale> {
        let tables = ScaleTables {
            rates: self.risk_free_rates,
            holidays: self.holidays,
        };
        share_scale(self.candles.root, self.document, self.splits, tables)
    }
}

#[derive(Debug)]
pub struct MinuteDay {
    pub day: Arc<SourceDays>,
    pub model: Model,
    pub ticks: Option<SaleTicks>,
    pub minute_rows: Vec<MinuteRow>,
    pub archived_dates: BTreeSet<Date>,
    pub labels: Vec<String>,
    pub events: Vec<Event>,
    pub daily: Option<DailySpots>,
}

fn refused(out: LeftOut) -> RunError {
    match out.status == BEFORE_SPLIT {
        true => RunError::NotBacktestable(vec![Reason::new(BEFORE_SPLIT, None, out.detail)]),
        false => RunError::Unsupported(out.detail),
    }
}

fn kept(days: &mut RunDays, date: Date) -> Result<(), RunError> {
    if let Some(out) = days.left_out.remove(&date) {
        return Err(refused(out));
    }
    match days.dates.contains(&date) {
        true => Ok(()),
        false => Err(RunError::Unsupported(format!("no candle day on {date}"))),
    }
}

pub fn minute_day(
    ask: &MinuteAsk<'_>,
    read: Option<ReadChain>,
    stop: &AtomicBool,
) -> Result<MinuteDay, RunError> {
    let (document, candles) = (ask.document, &ask.candles);
    let (fill, delay) = ask.fill;
    candle_timeframe(ask.bar)?;
    if delay.is_some_and(|delay| delay != 0) {
        return Err(RunError::Unsupported(ONE_FRAME.to_string()));
    }
    let model = fill.on_candles(candles.slippage_paise)?;
    refuse_document(document, candles, ask.bar)?;
    let walked = match &document.underlying {
        Underlying::Stock { symbol } => stock_walked(ask, symbol, stop)?,
        Underlying::Index { .. } => index_walked(ask, read, stop)?,
    };
    let Walked {
        source,
        mut days,
        surveyed,
        kept: held,
    } = walked;
    let date = ask.date;
    kept(&mut days, date)?;
    let ticks = sale_ticks(candles, document, &[date], ask.ticks)?;
    let share = ask.share_scale();
    let ticks = ticks.map(|ticks| ticks.with_share(share));
    let earlier = (candles.root, ask.holidays);
    let daily = daily_spots(document, earlier, &[date], stop)?;
    let opened = match (held, &source) {
        (Some(day), Walker::Index(path)) => path.opened(date, day),
        _ => source.open(date),
    };
    let day = match opened {
        Ok(day) => day,
        Err(error) => {
            return Err(refused(LeftOut::of_failed_open(date, error)?));
        }
    };
    let splits = Splits::new(document, ask.splits, ask.holidays);
    if let Some(unscaled) = splits.refuses(document, &day) {
        return Err(RunError::NotBacktestable(vec![unscaled.into()]));
    }
    let bar_seconds = source.grid().bar_seconds();
    let mut events = Vec::new();
    with_bar_events(&mut events, bar_seconds / 60, &surveyed.bars);
    let scaled = day
        .share_scale()
        .map(|scale| ScaledDays::of(date, &scale.traded));
    let mut labels = scale_labels(ask.splits, scaled.as_slice());
    labels.extend(candle_labels(
        candles,
        document,
        bar_seconds,
        &surveyed.bars,
    ));
    labels.extend(daily.as_ref().and_then(DailySpots::label));
    Ok(MinuteDay {
        day: Arc::new(day),
        model,
        ticks,
        minute_rows: surveyed.minute_rows,
        archived_dates: days.archived_dates,
        labels,
        events,
        daily,
    })
}

struct Walked {
    source: Walker,
    days: RunDays,
    surveyed: Survey,
    kept: Option<ChainDay>,
}

fn stock_walked(ask: &MinuteAsk<'_>, symbol: &str, stop: &AtomicBool) -> Result<Walked, RunError> {
    let (document, candles) = (ask.document, &ask.candles);
    let source = stock_walker_on((document, symbol), candles, (ask.bar, ask.sessions))?;
    let source = source.with_share(ask.share_scale());
    let range = (ask.date, ask.date);
    let mut days = stock_run_days(candles.root, (document, symbol), range)?;
    let surveyed = stock_survey(&source, &mut days, stop)?;
    Ok(Walked {
        source: Walker::Stock(source),
        days,
        surveyed,
        kept: None,
    })
}

fn index_walked(
    ask: &MinuteAsk<'_>,
    read: Option<ReadChain>,
    stop: &AtomicBool,
) -> Result<Walked, RunError> {
    let (document, candles) = (ask.document, &ask.candles);
    let source = path_source_on(document, candles, ask.bar, ask.sessions)?;
    let range = (ask.date, ask.date);
    let mut days = candle_days(candles.root, source.underlying(), source.timeframe(), range)?;
    let reads = minute_reads(document);
    let profile = (!reads.is_empty()).then_some(Profile {
        reads: &reads,
        pricing: Pricing {
            rates: ask.risk_free_rates,
            sessions: ask.sessions,
        },
    });
    let (surveyed, kept) = match read {
        Some(read) => shared_survey(&source, &mut days, (ask.date, read), profile, stop)?,
        None => (survey(&source, &mut days, profile, stop)?, None),
    };
    Ok(Walked {
        source: Walker::Index(source),
        days,
        surveyed,
        kept,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_replay.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_stock_replay.rs"]
mod stock_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/scaled_replay.rs"]
mod scaled_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/stock_underlying_days.rs"]
mod stock_underlying_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/crossing_without_chain.rs"]
mod crossing_without_chain_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_stock_breakout.rs"]
mod stock_breakout_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_stock_expiry.rs"]
mod stock_expiry_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/stock_underlying_held.rs"]
mod stock_underlying_held_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_delta.rs"]
mod delta_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_delta_floor.rs"]
mod delta_floor_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_own_delta.rs"]
mod own_delta_tests;
