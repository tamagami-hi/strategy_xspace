use super::input::{LeftOut, RunError};
use super::session::{DayWindow, RunDays};
use crate::archive::chain::columns::Side;
use crate::archive::layout::Underlying;
use crate::candles::calendar::index_days_at;
use crate::candles::iv::IvForm;
use crate::candles::names::Timeframe;
use crate::candles::path::PathOrder;
use crate::candles::path_source::PathSource;
use crate::candles::read::ChainDay;
use crate::expr::MinuteSeries;
use crate::registry::key::{Index, Key};
use crate::registry::minutes::{
    MinuteRow, Pricing, earlier_days, path_minute_rows, session_minutes,
};
use crate::registry::record::{KeyRecord, Record};
use crate::registry::table::Registry;
use crate::results::daily::DayStatus;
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
}

#[derive(Debug, Default)]
pub(super) struct Survey {
    pub(super) registry: Registry,
    pub(super) expiries: BTreeMap<Date, Date>,
    pub(super) minute_rows: Vec<MinuteRow>,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Profile<'a> {
    pub(super) reads: &'a [(MinuteSeries, usize)],
    pub(super) pricing: Pricing<'a>,
}

pub(super) fn uncovered(days: &impl Holds, window: DayWindow) -> Option<i32> {
    let grid = days.walked()?.grid;
    let chain = days.chain()?;
    let covered = chain.first_from(window.end + 1) - chain.first_from(window.start + 1);
    let seconds = window.end.saturating_sub(window.start);
    let missing = seconds.saturating_sub(grid.point_seconds() * covered as u64);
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
    let calendar = index_days_at(root, name, timeframe).map_err(unclassified)?;
    let chain_dates: BTreeSet<Date> = calendar
        .days
        .iter()
        .filter(|day| day.chain)
        .map(|day| day.date)
        .collect();
    let in_range = |date: &Date| from <= *date && *date <= to;
    let mut held: BTreeMap<Date, Vec<String>> = BTreeMap::new();
    for other in Timeframe::every().filter(|other| *other != timeframe) {
        for day in index_days_at(root, name, other).map_err(unclassified)?.days {
            held.entry(day.date).or_default().push(other.folder());
        }
    }
    let dates: BTreeSet<Date> = calendar
        .days
        .iter()
        .map(|day| day.date)
        .chain(held.keys().copied())
        .filter(in_range)
        .collect();
    let folder = timeframe.folder();
    let left_out = dates
        .iter()
        .filter(|date| !chain_dates.contains(date))
        .map(|date| {
            let detail = match held.get(date) {
                Some(folders) => format!(
                    "no {folder} candle chain file for {name} on {date}, only {} candles, which are not resampled (Q-116)",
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
    days: &RunDays,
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
        survey.expiries.insert(date, day.header.expiry_date);
        assign(&mut survey.registry, source.underlying(), &day)?;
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

fn assign(registry: &mut Registry, underlying: Underlying, day: &ChainDay) -> Result<(), RunError> {
    let index = Index::classified(underlying)
        .ok_or_else(|| RunError::Unsupported(format!("{} is unclassified", underlying.name())))?;
    let strikes = day
        .reading
        .frames
        .first()
        .map(|frame| frame.strikes.as_slice());
    for strike_paise in strikes.unwrap_or_default() {
        for side in [Side::Call, Side::Put] {
            let key = Key::IndexOption {
                index,
                expiry: day.header.expiry_date,
                strike_paise: *strike_paise,
                side,
            };
            if registry.id(&key).is_none() {
                let id = registry.assigned() + 1;
                let record = Record::Key(KeyRecord { id, key });
                registry
                    .apply(&record)
                    .map_err(|error| RunError::Unsupported(error.to_string()))?;
            }
        }
    }
    Ok(())
}
