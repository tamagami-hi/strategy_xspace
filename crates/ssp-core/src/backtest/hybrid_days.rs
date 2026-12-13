use super::candle::{Survey, candle_days, survey};
use super::input::{RunError, RunInput};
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

#[derive(Debug)]
pub(super) struct HybridSource {
    pub(super) seconds: RunSource,
    pub(super) candles: PathSource,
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
}

pub(super) fn hybrid_days(
    input: &RunInput<'_>,
    document: &Document,
    (source, root): (&PathSource, &Path),
    stop: &AtomicBool,
) -> Result<Split, RunError> {
    let fields = input.fields;
    let underlying = traded_underlying(document)?.0;
    let mut seconds = run_days(input, underlying)?;
    let candles = candle_days(
        root,
        underlying,
        source.timeframe(),
        (fields.date_from, fields.date_to),
    )?;
    let per_second: BTreeSet<Date> = seconds.run_dates().into_iter().collect();
    let mut walked = RunDays {
        archived_dates: candles.archived_dates.clone(),
        dates: candles
            .run_dates()
            .into_iter()
            .filter(|date| !per_second.contains(date))
            .collect(),
        days: BTreeMap::new(),
        left_out: BTreeMap::new(),
    };
    let surveyed = survey(source, (&mut walked, input.registry), None, stop)?;
    let on_candles: BTreeSet<Date> = walked.run_dates().into_iter().collect();
    let dates: BTreeSet<Date> = seconds.dates.union(&candles.dates).copied().collect();
    let mut left_out = BTreeMap::new();
    for date in &dates {
        if per_second.contains(date) || on_candles.contains(date) {
            continue;
        }
        let archived = seconds
            .left_out
            .get(date)
            .filter(|_| seconds.days.contains_key(date));
        let out = walked
            .left_out
            .remove(date)
            .or_else(|| archived.cloned())
            .or_else(|| candles.left_out.get(date).cloned())
            .or_else(|| seconds.left_out.get(date).cloned());
        if let Some(out) = out {
            left_out.insert(*date, out);
        }
    }
    seconds.archived_dates.extend(candles.archived_dates);
    Ok(Split {
        days: RunDays {
            archived_dates: seconds.archived_dates,
            dates,
            days: seconds.days,
            left_out,
        },
        on_candles,
        survey: surveyed,
    })
}
