use super::candle::{Profile, Survey, candle_days, survey, with_earlier};
use super::candle_stock::Walker;
use super::input::{LeftOut, RunError, RunInput};
use super::run_source::RunSource;
use super::session::{RunDays, run_days, traded_underlying};
use crate::candles::path_source::PathSource;
use crate::clock::sources::SourceDays;
use crate::clock::{ClockError, Opens};
use crate::spec::document::Document;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::AtomicBool;
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Prefer {
    Seconds,
    Minutes,
}

impl Prefer {
    pub const ALL: [Self; 2] = [Self::Seconds, Self::Minutes];

    pub fn name(self) -> &'static str {
        match self {
            Self::Seconds => "seconds",
            Self::Minutes => "minutes",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|prefer| prefer.name() == name)
    }
}

#[derive(Debug)]
pub(super) struct HybridSource {
    pub(super) seconds: RunSource,
    pub(super) candles: Walker,
    pub(super) on_candles: BTreeSet<Date>,
}

impl Opens for HybridSource {
    type Day = SourceDays;

    fn open(&self, date: Date) -> Result<SourceDays, ClockError> {
        match self.on_candles.contains(&date) {
            true => self.candles.open(date),
            false => self.seconds.open(date),
        }
    }
}

#[derive(Debug)]
pub(super) struct Split {
    pub(super) days: RunDays,
    pub(super) on_candles: BTreeSet<Date>,
    pub(super) survey: Survey,
    pub(super) fallbacks: BTreeMap<Date, String>,
}

pub(super) fn candle_candidates(
    prefer: Prefer,
    per_second: &BTreeSet<Date>,
    held: Vec<Date>,
) -> BTreeSet<Date> {
    match prefer {
        Prefer::Seconds => held
            .into_iter()
            .filter(|date| !per_second.contains(date))
            .collect(),
        Prefer::Minutes => held.into_iter().collect(),
    }
}

pub(super) fn fallback_why(prefer: Prefer, date: Date, passed_over: Option<&LeftOut>) -> String {
    let first = match prefer {
        Prefer::Seconds => "PRJ-17: seconds first",
        Prefer::Minutes => "PRJ-17: minutes first",
    };
    match (prefer, passed_over) {
        (Prefer::Seconds, None) => {
            format!("the archive holds no day {date}, so it runs on FYERS candles ({first})")
        }
        (Prefer::Seconds, Some(out)) => format!(
            "the archive's day {date} is left out ({}: {}), so it runs on FYERS candles ({first})",
            out.status, out.detail
        ),
        (Prefer::Minutes, None) => format!(
            "FYERS's candles hold no day {date}, so it runs per second from the archive ({first})"
        ),
        (Prefer::Minutes, Some(out)) => format!(
            "FYERS's candle day {date} is left out ({}: {}), so it runs per second from the archive ({first})",
            out.status, out.detail
        ),
    }
}

fn restarts(per_second: &BTreeSet<Date>, on_candles: &BTreeSet<Date>) -> Vec<Date> {
    let mut last = None;
    let mut starts = Vec::new();
    for date in per_second.union(on_candles) {
        let here = on_candles.contains(date);
        if here && last == Some(false) {
            starts.push(*date);
        }
        last = Some(here);
    }
    starts
}

pub(super) struct Sides {
    pub(super) seconds: RunDays,
    pub(super) held: BTreeSet<Date>,
    pub(super) candles: RunDays,
}

pub(super) fn hybrid_days(
    input: &RunInput<'_>,
    (document, prefer): (&Document, Prefer),
    (source, root, profile): (&PathSource, &Path, Option<Profile<'_>>),
    stop: &AtomicBool,
) -> Result<Split, RunError> {
    let fields = input.fields;
    let underlying = traded_underlying(document)?.0;
    let seconds = run_days(input, underlying)?;
    let candles = candle_days(
        root,
        underlying,
        source.timeframe(),
        (fields.date_from, fields.date_to),
    )?;
    let per_second: BTreeSet<Date> = seconds.run_dates().into_iter().collect();
    let mut walked = candidates(prefer, &per_second, &candles);
    let mut surveyed = survey(source, (&mut walked, input.registry), profile, stop)?;
    if let Some(profile) = profile {
        let on_candles: BTreeSet<Date> = walked.run_dates().into_iter().collect();
        let starts = restarts(&per_second, &on_candles);
        let rows = std::mem::take(&mut surveyed.minute_rows);
        surveyed.minute_rows = with_earlier(source, &walked, (rows, &starts), profile, stop)?;
    }
    let held = seconds.days.keys().copied().collect();
    let sides = Sides {
        seconds,
        held,
        candles,
    };
    Ok(split(prefer, sides, walked, surveyed))
}

pub(super) fn candidates(
    prefer: Prefer,
    per_second: &BTreeSet<Date>,
    candles: &RunDays,
) -> RunDays {
    RunDays {
        archived_dates: candles.archived_dates.clone(),
        dates: candle_candidates(prefer, per_second, candles.run_dates()),
        days: BTreeMap::new(),
        left_out: BTreeMap::new(),
    }
}

pub(super) fn split(prefer: Prefer, sides: Sides, walked: RunDays, survey: Survey) -> Split {
    let Sides {
        mut seconds,
        held,
        candles,
    } = sides;
    let per_second: BTreeSet<Date> = seconds.run_dates().into_iter().collect();
    let on_candles: BTreeSet<Date> = walked.run_dates().into_iter().collect();
    let dates: BTreeSet<Date> = seconds.dates.union(&candles.dates).copied().collect();
    let candle_out = |date: &Date| {
        let surveyed = walked.left_out.get(date);
        surveyed.or_else(|| candles.left_out.get(date))
    };
    let mut fallbacks = BTreeMap::new();
    let mut left_out = BTreeMap::new();
    for date in &dates {
        let on_seconds = per_second.contains(date) && !on_candles.contains(date);
        let fell_back = match prefer {
            Prefer::Seconds => on_candles
                .contains(date)
                .then(|| seconds.left_out.get(date)),
            Prefer::Minutes => on_seconds.then(|| candle_out(date)),
        };
        if let Some(passed_over) = fell_back {
            fallbacks.insert(*date, fallback_why(prefer, *date, passed_over));
        }
        if on_seconds || on_candles.contains(date) {
            continue;
        }
        let archived = seconds.left_out.get(date).filter(|_| held.contains(date));
        let out = match prefer {
            Prefer::Seconds => walked
                .left_out
                .get(date)
                .or(archived)
                .or_else(|| candles.left_out.get(date)),
            Prefer::Minutes => candle_out(date).or(archived),
        };
        if let Some(out) = out.or_else(|| seconds.left_out.get(date)) {
            left_out.insert(*date, out.clone());
        }
    }
    seconds.archived_dates.extend(candles.archived_dates);
    Split {
        days: RunDays {
            archived_dates: seconds.archived_dates,
            dates,
            days: seconds.days,
            left_out,
        },
        on_candles,
        survey,
        fallbacks,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/hybrid_days.rs"]
mod tests;
