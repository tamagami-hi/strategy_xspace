use super::candle_bars::DayBars;
use super::input::{LeftOut, RunError};
use super::session::{DayWindow, RunDays};
use crate::archive::chain::columns::Side;
use crate::archive::layout::Underlying;
use crate::candles::calendar::{chain_days_at, index_days_at};
use crate::candles::iv::IvForm;
use crate::candles::names::Timeframe;
use crate::candles::path::PathOrder;
use crate::candles::path_source::PathSource;
use crate::candles::read::ChainDay;
use crate::candles::stock_price::StockPrices;
use crate::costs::ticks::{SaleTicks, TickRow};
use crate::expr::MinuteSeries;
use crate::registry::candle_keys::left_out_by_registration;
use crate::registry::key::{Index, Key};
use crate::registry::minutes::{
    MinuteRow, Pricing, earlier_days, path_minute_rows, session_minutes,
};
use crate::registry::table::Registry;
use crate::results::daily::DayStatus;
use crate::spec::document::{self, Document};
use crate::view::Holds;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CandleRun<'a> {
    pub root: &'a Path,
    pub path: PathOrder,
    pub slippage_paise: u32,
    pub iv: Option<IvForm>,
    pub dhan: Option<&'a Path>,
}

pub(super) fn sale_ticks(
    candles: &CandleRun<'_>,
    document: &Document,
    dates: &[Date],
    nse: &[TickRow],
) -> Result<Option<SaleTicks>, RunError> {
    let name = super::matrix::name(document);
    if !super::matrix::trades_options(document) {
        return Ok(Some(SaleTicks::EMPTY.with_nse(nse, name)));
    }
    let prices = match &document.underlying {
        document::Underlying::Stock { symbol } => StockPrices::of(candles.root, symbol),
        document::Underlying::Index { .. } => None,
    };
    let Some(folder) = candles.dhan else {
        return Ok(Some(
            SaleTicks::EMPTY.with_prices(prices).with_nse(nse, name),
        ));
    };
    let exchange = super::session::exchange(document)?;
    let read = SaleTicks::read(folder, dates, exchange, name);
    let read =
        read.map_err(|error| RunError::Unsupported(format!("Dhan's tick sizes: {error}")))?;
    Ok(Some(read.with_prices(prices).with_nse(nse, name)))
}

#[derive(Debug, Default)]
pub(super) struct Survey {
    pub(super) expiries: BTreeMap<Date, Date>,
    pub(super) minute_rows: Vec<MinuteRow>,
    pub(super) bars: BTreeMap<Date, DayBars>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Profile<'a> {
    pub(super) reads: &'a [(MinuteSeries, usize)],
    pub(super) pricing: Pricing<'a>,
}

pub(super) fn uncovered(days: &impl Holds, window: DayWindow) -> Option<i32> {
    let grid = days.walked()?.grid;
    let chain = days.chain()?;
    let (from, to) = (window.start, window.end);
    let covered: u64 = (chain.first_from(from + 1)..chain.first_from(to + 1))
        .map(|frame| grid.point_seconds_at(chain.second(frame)))
        .sum();
    let unheld: u64 = days.built().map_or(0, |built| {
        built
            .missing_minutes()
            .map(|minute| (minute + 60).min(to).saturating_sub(minute.max(from)))
            .sum()
    });
    let missing = to.saturating_sub(from).saturating_sub(covered) + unheld;
    Some(i32::try_from(missing).unwrap_or(i32::MAX))
}

pub(super) fn candle_days(
    root: &Path,
    underlying: Underlying,
    timeframe: Timeframe,
    (from, to): (Date, Date),
) -> Result<RunDays, RunError> {
    let unclassified =
        |error: crate::candles::calendar::Unclassified| RunError::Unsupported(error.to_string());
    let name = underlying.name();
    let read_from = chain_days_at(root, name, timeframe).map_err(unclassified)?;
    let chain_dates: BTreeSet<Date> = read_from.keys().copied().collect();
    let in_range = |date: &Date| from <= *date && *date <= to;
    let mut held: BTreeMap<Date, Vec<String>> = BTreeMap::new();
    let mut listed: BTreeSet<Date> = BTreeSet::new();
    for other in Timeframe::every() {
        for day in index_days_at(root, name, other).map_err(unclassified)?.days {
            listed.insert(day.date);
            if other != timeframe && other != Timeframe::MINUTE {
                held.entry(day.date).or_default().push(other.folder());
            }
        }
    }
    let dates: BTreeSet<Date> = listed.into_iter().filter(in_range).collect();
    let lacking = match timeframe == Timeframe::MINUTE {
        true => Timeframe::MINUTE.folder(),
        false => format!("{} or {}", timeframe.folder(), Timeframe::MINUTE.folder()),
    };
    let left_out = dates
        .iter()
        .filter(|date| !chain_dates.contains(date))
        .map(|date| {
            let detail = match held.get(date) {
                Some(folders) => format!(
                    "no {lacking} candle chain file for {name} on {date}, only {} candles; a run's bars are built from 1MIN candles alone (BAR-8)",
                    folders.join(", ")
                ),
                None => format!(
                    "no candle chain file for {name} on {date}, which a run with legs reads"
                ),
            };
            (*date, LeftOut::new(*date, DayStatus::NoData, detail))
        })
        .collect();
    Ok(RunDays {
        archived_dates: chain_dates,
        dates,
        days: BTreeMap::new(),
        left_out,
    })
}

pub(super) fn survey(
    source: &PathSource,
    (days, registry): (&mut RunDays, &Registry),
    profile: Option<Profile<'_>>,
    stop: &AtomicBool,
) -> Result<Survey, RunError> {
    let mut survey = Survey::default();
    let mut walked_rows = Vec::new();
    for date in days.run_dates() {
        if stop.load(Ordering::Relaxed) {
            return Err(RunError::Stopped);
        }
        let Ok(day) = source.read(date) else {
            continue;
        };
        if let Some(detail) = unregistered(registry, source.underlying(), &day)? {
            days.left_out
                .insert(date, LeftOut::unregistered(date, detail));
            continue;
        }
        survey.expiries.insert(date, day.header.expiry_date);
        if let Some(bars) = DayBars::of(source, &day) {
            survey.bars.insert(date, bars);
        }
        if let Some(profile) = profile {
            walked_rows.extend(rows_of(source, &day, profile));
        }
    }
    if let (Some(profile), Some(first)) = (profile, days.run_dates().first().copied()) {
        let earlier = earlier_rows(source, days, first, profile, stop)?;
        survey.minute_rows = earlier.into_iter().chain(walked_rows).collect();
    }
    Ok(survey)
}

fn rows_of(source: &PathSource, day: &ChainDay, profile: Profile<'_>) -> Vec<MinuteRow> {
    let walked = Arc::new(source.walk(day));
    path_minute_rows(&walked, source.iv(), profile.pricing)
}

pub(super) fn with_earlier(
    source: &PathSource,
    days: &RunDays,
    (rows, starts): (Vec<MinuteRow>, &[Date]),
    profile: Profile<'_>,
    stop: &AtomicBool,
) -> Result<Vec<MinuteRow>, RunError> {
    let mut by_day: BTreeMap<Date, Vec<MinuteRow>> = BTreeMap::new();
    for row in rows {
        by_day.entry(row.date).or_default().push(row);
    }
    for start in starts {
        let mut earlier: BTreeMap<Date, Vec<MinuteRow>> = BTreeMap::new();
        for row in earlier_rows(source, days, *start, profile, stop)? {
            earlier.entry(row.date).or_default().push(row);
        }
        for (date, rows) in earlier {
            by_day.entry(date).or_insert(rows);
        }
    }
    Ok(by_day.into_values().flatten().collect())
}

fn earlier_rows(
    source: &PathSource,
    days: &RunDays,
    first: Date,
    profile: Profile<'_>,
    stop: &AtomicBool,
) -> Result<Vec<MinuteRow>, RunError> {
    let Some(minutes) =
        session_minutes(profile.pricing.sessions, source.underlying().name(), first)
    else {
        return Ok(Vec::new());
    };
    let mut wanted: Vec<(MinuteSeries, usize)> = profile.reads.to_vec();
    let mut found: Vec<Vec<MinuteRow>> = Vec::new();
    for date in days.archived_dates.range(..first).rev() {
        wanted.retain(|(_, days)| *days > 0);
        if wanted.is_empty() {
            break;
        }
        if stop.load(Ordering::Relaxed) {
            return Err(RunError::Stopped);
        }
        let Ok(day) = source.read(*date) else {
            continue;
        };
        let rows = rows_of(source, &day, profile);
        for (series, days) in &mut wanted {
            if earlier_days(&rows, first, *series, 1, minutes).is_some() {
                *days -= 1;
            }
        }
        found.push(rows);
    }
    Ok(found.into_iter().rev().flatten().collect())
}

fn unregistered(
    registry: &Registry,
    underlying: Underlying,
    day: &ChainDay,
) -> Result<Option<String>, RunError> {
    let index = Index::classified(underlying)
        .ok_or_else(|| RunError::Unsupported(format!("{} is unclassified", underlying.name())))?;
    let strikes = day
        .reading
        .frames
        .first()
        .map(|frame| frame.strikes.as_slice())
        .unwrap_or_default();
    let keys: Vec<Key> = strikes
        .iter()
        .flat_map(|strike_paise| {
            [Side::Call, Side::Put].map(|side| Key::IndexOption {
                index,
                expiry: day.header.expiry_date,
                strike_paise: *strike_paise,
                side,
            })
        })
        .collect();
    Ok(missing_ids(registry, &keys))
}

pub(super) fn missing_ids(registry: &Registry, keys: &[Key]) -> Option<String> {
    let missing: Vec<&Key> = keys
        .iter()
        .filter(|key| registry.id(key).is_none())
        .collect();
    let first = missing.first()?;
    let unregistrable = missing
        .iter()
        .find_map(|key| left_out_by_registration(key).map(|why| (key, why)));
    let then = match unregistrable {
        Some((key, why)) => format!("registry_check leaves {} out: {why}", key.spelling()),
        None => "registry_check registers the candle files".to_string(),
    };
    Some(format!(
        "the registry has no id for {} of the day's {} contracts, {} first, and a run names its fills by the registry's ids (SID-7); {then}",
        missing.len(),
        keys.len(),
        first.spelling()
    ))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/candle_ids.rs"]
mod tests;
