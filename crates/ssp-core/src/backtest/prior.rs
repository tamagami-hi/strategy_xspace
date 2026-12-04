use super::day::{DayRun, DaySetup, Start};
use super::input::{RunError, RunInput};
use super::run_source::readable_chain;
use super::session::traded_underlying;
use super::vix::VixDay;
use crate::catalogue::object::Reason;
use crate::spec::breakout::DayRange;
use crate::spec::document::{BreakoutSource, Document, Entry};
use crate::view::Holds;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::Date;

pub const NOT_BACKTESTABLE: &str = "range_day_not_backtestable";

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WindowDay {
    Read(DayRange),
    NotBacktestable(Vec<Reason>),
}

impl WindowDay {
    pub fn range(&self) -> DayRange {
        match self {
            Self::Read(range) => *range,
            Self::NotBacktestable(_) => None,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Past {
    pub ranges: Vec<DayRange>,
    pub refused: Vec<(Date, Vec<Reason>)>,
}

impl Past {
    pub fn read(&mut self, date: Date, read: WindowDay) {
        self.ranges.push(read.range());
        if let WindowDay::NotBacktestable(reasons) = read {
            self.refused.push((date, reasons));
        }
    }

    pub fn refused_within(&self, window: &[Date]) -> Vec<(Date, Vec<Reason>)> {
        let within = self
            .refused
            .iter()
            .filter(|(date, _)| window.contains(date));
        within.cloned().collect()
    }
}

pub fn day_range<D: Holds + Clone>(
    setup: &DaySetup<'_>,
    day: D,
    vix: VixDay,
    dates: Arc<BTreeSet<Date>>,
) -> Result<WindowDay, RunError> {
    let run = match DayRun::open_with_days(setup, day, vix, Start::DAY, dates) {
        Err(RunError::NotBacktestable(reasons)) => return Ok(WindowDay::NotBacktestable(reasons)),
        opened => opened?,
    };
    let range = run.finish(&AtomicBool::new(false))?.day_range;
    Ok(WindowDay::Read(range))
}

pub fn same_range(one: &Document, other: &Document) -> bool {
    let (Entry::RangeBreakout(mine), Entry::RangeBreakout(theirs)) = (&one.entry, &other.entry)
    else {
        return false;
    };
    if matches!(mine.source, BreakoutSource::Leg(_)) {
        return one == other;
    }
    let drawn = mine.source == theirs.source
        && mine.range_start == theirs.range_start
        && mine.range_end == theirs.range_end;
    let window = mine.kind == theirs.kind && mine.range_days == theirs.range_days;
    drawn && window && one.underlying == other.underlying && one.session == other.session
}

pub(super) fn usable(
    input: &RunInput<'_>,
    document: &Document,
    date: Date,
) -> Result<bool, RunError> {
    if super::matrix::source_kind(document).is_some() && !super::matrix::trades_options(document) {
        return Ok(true);
    }
    let underlying = traded_underlying(document)?.0;
    let untrusted = input.fields.include_untrusted_days;
    Ok(readable_chain(input.archive, underlying, date, untrusted))
}
