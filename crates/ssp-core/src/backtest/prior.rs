use super::day::{DayRun, DaySetup, Start};
use super::input::{LeftOut, RunError, RunInput};
use super::run_source::{RunSource, readable_chain};
use super::session::traded_underlying;
use super::vix::VixDay;
use crate::clock::Opens;
use crate::clock::sources::SourceDays;
use crate::spec::breakout::DayRange;
use crate::spec::document::Document;
use crate::view::Holds;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::Date;

pub fn day_range<D: Holds + Clone>(
    setup: &DaySetup<'_>,
    day: D,
    vix: VixDay,
    dates: Arc<BTreeSet<Date>>,
) -> Result<DayRange, RunError> {
    let run = match DayRun::open_with_days(setup, day, vix, Start::DAY, dates) {
        Err(RunError::NotBacktestable(_)) => return Ok(None),
        opened => opened?,
    };
    Ok(run.finish(&AtomicBool::new(false))?.day_range)
}

fn usable(input: &RunInput<'_>, document: &Document, date: Date) -> Result<bool, RunError> {
    if super::matrix::source_kind(document).is_some() && !super::matrix::trades_options(document) {
        return Ok(true);
    }
    let underlying = traded_underlying(document)?.0;
    let untrusted = input.fields.include_untrusted_days;
    Ok(readable_chain(input.archive, underlying, date, untrusted))
}

pub(super) fn opened_before(
    input: &RunInput<'_>,
    document: &Document,
    source: &RunSource,
    date: Date,
) -> Result<Option<Arc<SourceDays>>, RunError> {
    if !usable(input, document, date)? {
        return Ok(None);
    }
    match source.open(date) {
        Ok(day) => Ok(Some(Arc::new(day))),
        Err(error) => LeftOut::of_failed_open(date, error).map(|_| None),
    }
}
