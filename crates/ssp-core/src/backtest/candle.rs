use super::candle_bars::DayBars;
use super::input::{LeftOut, RunError};
use super::session::{DayWindow, RunDays};
use super::splits::BEFORE_SPLIT;
use crate::archive::layout::Underlying;
use crate::candles::calendar::{Unclassified, chain_days_at, classified, index_days_at};
use crate::candles::delta::DeltaForm;
use crate::candles::iv::{EntryIvForm, IvForm};
use crate::candles::names::{Place, Segment, Timeframe, folder_name};
use crate::candles::path::PathOrder;
use crate::candles::path_source::{PathDayError, PathSource};
use crate::candles::read::ChainDay;
use crate::candles::replay_day::ReadChain;
use crate::candles::stock_price::StockPrices;
use crate::clock::ClockError;
use crate::costs::ticks::{SaleTicks, TickRow};
use crate::exchange::UnderlyingKind;
use crate::expr::MinuteSeries;
use crate::market_table::minutes::{
    MinuteRow, Pricing, earlier_days, path_minute_rows, session_minutes,
};
use crate::results::daily::DayStatus;
use crate::spec::document::{self, Document};
use crate::view::Holds;
use std::borrow::Cow;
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
    pub entry_iv: Option<EntryIvForm>,
    pub delta: DeltaForm,
    pub dhan: Option<&'a Path>,
}

impl CandleRun<'_> {
    pub fn reads_fyers_delta(&self, document: &Document) -> bool {
        self.delta.reads_fyers() && document.reads_delta()
    }
}

pub(super) type Unread = Vec<(Date, RunError)>;

pub(super) fn sale_ticks(
    candles: &CandleRun<'_>,
    document: &Document,
    dates: &[Date],
    nse: &[TickRow],
) -> Result<Option<SaleTicks>, RunError> {
    let (ticks, unread) = sale_ticks_each(candles, document, dates, nse)?;
    match unread.into_iter().next() {
        Some((_, error)) => Err(error),
        None => Ok(ticks),
    }
}

pub(super) fn sale_ticks_each(
    candles: &CandleRun<'_>,
    document: &Document,
    dates: &[Date],
    nse: &[TickRow],
) -> Result<(Option<SaleTicks>, Unread), RunError> {
    let name = super::matrix::name(document);
    if !super::matrix::trades_options(document) {
        return Ok((Some(SaleTicks::EMPTY.with_nse(nse, name)), Vec::new()));
    }
    let prices = match &document.underlying {
        document::Underlying::Stock { symbol } => StockPrices::of(candles.root, symbol),
        document::Underlying::Index { .. } => None,
    };
    let Some(folder) = candles.dhan else {
        let ticks = SaleTicks::EMPTY.with_prices(prices).with_nse(nse, name);
        return Ok((Some(ticks), Vec::new()));
    };
    let exchange = super::session::exchange(document)?;
    let (read, unread) = SaleTicks::read_each(folder, dates, exchange, name);
    let unread = unread
        .into_iter()
        .map(|(date, error)| {
            let error = RunError::Unsupported(format!("Dhan's tick sizes: {error}"));
            (date, error)
        })
        .collect();
    Ok((Some(read.with_prices(prices).with_nse(nse, name)), unread))
}

#[derive(Debug, Clone, Default)]
pub(super) struct Survey {
    pub(super) expiries: BTreeMap<Date, Date>,
    pub(super) minute_rows: Vec<MinuteRow>,
    pub(super) bars: BTreeMap<Date, DayBars>,
}

impl Survey {
    pub(super) fn without(&self, left_out: &[LeftOut]) -> Cow<'_, Self> {
        let split = left_out.iter().filter(|out| out.status == BEFORE_SPLIT);
        let gone: BTreeSet<Date> = split.map(|out| out.date).collect();
        if gone.is_empty() {
            return Cow::Borrowed(self);
        }
        let mut kept = self.clone();
        kept.expiries.retain(|date, _| !gone.contains(date));
        kept.bars.retain(|date, _| !gone.contains(date));
        Cow::Owned(kept)
    }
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
    let unclassified = |error: Unclassified| RunError::Unsupported(error.to_string());
    let name = underlying.name();
    let read_from = chain_days_at(root, name, timeframe).map_err(unclassified)?;
    let chain_dates: BTreeSet<Date> = read_from.keys().copied().collect();
    let in_range = |date: &Date| from <= *date && *date <= to;
    let mut held: BTreeMap<Date, Vec<String>> = BTreeMap::new();
    let mut listed: BTreeSet<Date> = BTreeSet::new();
    for other in Timeframe::every() {
        for date in listed_at(root, name, other, (from, to)).map_err(unclassified)? {
            listed.insert(date);
            if other != timeframe && other != Timeframe::MINUTE {
                held.entry(date).or_default().push(other.folder());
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

fn listed_at(
    root: &Path,
    name: &str,
    timeframe: Timeframe,
    (from, to): (Date, Date),
) -> Result<Vec<Date>, Unclassified> {
    if from != to {
        let days = index_days_at(root, name, timeframe)?.days;
        return Ok(days.into_iter().map(|day| day.date).collect());
    }
    let exchange = classified(UnderlyingKind::Index, name)?;
    let held = [Segment::Chain, Segment::Index].into_iter().any(|segment| {
        let place = Place {
            timeframe,
            segment,
            exchange,
            folder: Some(folder_name(name)),
            date: from,
        };
        root.join(place.relative()).is_file()
    });
    Ok(held.then_some(from).into_iter().collect())
}

pub(super) fn shared_survey(
    source: &PathSource,
    days: &mut RunDays,
    (date, read): (Date, ReadChain),
    profile: Option<Profile<'_>>,
    stop: &AtomicBool,
) -> Result<(Survey, Option<ChainDay>), RunError> {
    let mut survey = Survey::default();
    let mut kept = None;
    let dates = days.run_dates();
    if dates.contains(&date) {
        if stop.load(Ordering::Relaxed) {
            return Err(RunError::Stopped);
        }
        if let Some(day) = surveyed(days, date, source.read_shared(date, read))? {
            survey.expiries.insert(date, day.header.expiry_date);
            if let Some(bars) = DayBars::of(source, &day) {
                survey.bars.insert(date, bars);
            }
            kept = Some(day);
        }
    }
    if let (Some(profile), Some(first)) = (profile, dates.first().copied()) {
        survey.minute_rows = earlier_rows(source, (days, first, &BTreeMap::new()), profile, stop)?;
    }
    Ok((survey, kept))
}

pub(super) fn survey(
    source: &PathSource,
    days: &mut RunDays,
    profile: Option<Profile<'_>>,
    stop: &AtomicBool,
) -> Result<Survey, RunError> {
    let mut survey = Survey::default();
    let mut walked_rows = Vec::new();
    for date in days.run_dates() {
        if stop.load(Ordering::Relaxed) {
            return Err(RunError::Stopped);
        }
        let Some(day) = surveyed(days, date, source.read(date))? else {
            continue;
        };
        survey.expiries.insert(date, day.header.expiry_date);
        if let Some(bars) = DayBars::of(source, &day) {
            survey.bars.insert(date, bars);
        }
        if let Some(profile) = profile {
            walked_rows.extend(rows_of(source, &day, profile));
        }
    }
    if let (Some(profile), Some(first)) = (profile, days.run_dates().first().copied()) {
        let earlier = earlier_rows(source, (days, first, &BTreeMap::new()), profile, stop)?;
        survey.minute_rows = earlier.into_iter().chain(walked_rows).collect();
    }
    Ok(survey)
}

pub(super) fn surveyed<T>(
    days: &mut RunDays,
    date: Date,
    read: Result<T, PathDayError>,
) -> Result<Option<T>, RunError> {
    match read {
        Ok(read) => Ok(Some(read)),
        Err(error) => {
            let out = LeftOut::of_failed_open(date, ClockError::Candles(error))?;
            days.left_out.insert(date, out);
            Ok(None)
        }
    }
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
        for row in earlier_rows(source, (days, *start, &by_day), profile, stop)? {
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
    (days, first, held): (&RunDays, Date, &BTreeMap<Date, Vec<MinuteRow>>),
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
        let mut count = |rows: &[MinuteRow]| {
            for (series, days) in &mut wanted {
                if earlier_days(rows, first, *series, 1, minutes).is_some() {
                    *days -= 1;
                }
            }
        };
        if let Some(rows) = held.get(date) {
            count(rows);
            continue;
        }
        let Ok(day) = source.read(*date) else {
            continue;
        };
        let rows = rows_of(source, &day, profile);
        count(&rows);
        found.push(rows);
    }
    Ok(found.into_iter().rev().flatten().collect())
}
