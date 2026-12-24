use super::day::DaySetup;
use super::days::Wave;
use super::input::{LeftOut, RunError, RunInput};
use super::prior::{WindowDay, day_range, same_range, usable};
use super::run_source::{RunSource, run_source};
use super::runner::Runner;
use super::splits::{Splits, unread};
use super::threads::each;
use super::vix::VixDay;
use crate::clock::Clock;
use crate::clock::sources::SourceDays;
use std::collections::BTreeSet;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::Date;

struct Read<'a> {
    leader: usize,
    setup: DaySetup<'a>,
    dates: Arc<BTreeSet<Date>>,
    read: WindowDay,
}

fn leaders(runners: &[Runner<'_>]) -> Vec<usize> {
    let documents: Vec<_> = runners.iter().map(|runner| runner.document).collect();
    (0..documents.len())
        .map(|place| {
            let shares = |earlier: &usize| same_range(documents[*earlier], documents[place]);
            (0..place).find(shares).unwrap_or(place)
        })
        .collect()
}

fn opened(
    clock: &mut Clock<RunSource>,
    date: Date,
    stop: &AtomicBool,
) -> Result<Option<Arc<SourceDays>>, RunError> {
    let Some((_, opened)) = clock.next_day_or_stop(stop) else {
        return Err(RunError::Archive(format!("the window has no day {date}")));
    };
    match opened {
        Ok(day) => Ok(Some(day)),
        Err(error) => LeftOut::of_failed_open(date, error).map(|_| None),
    }
}

fn reads<'a>(
    runners: &[Runner<'a>],
    leaders: &[usize],
    within: impl Fn(usize) -> bool,
) -> Result<Vec<Read<'a>>, RunError> {
    let led = (0..runners.len()).filter(|place| leaders[*place] == *place && within(*place));
    led.map(|place| {
        let runner = &runners[place];
        Ok(Read {
            leader: place,
            setup: runner.window_setup()?,
            dates: Arc::clone(&runner.archived_dates),
            read: WindowDay::Read(None),
        })
    })
    .collect()
}

pub(super) fn warm_windows(
    input: &RunInput<'_>,
    wave: &Wave<'_>,
    (runners, splits): (&mut [Runner<'_>], &Splits),
    first: Option<Date>,
    stop: &AtomicBool,
) -> Result<u32, RunError> {
    let Some(first) = first else {
        return Ok(0);
    };
    let windows: Vec<Vec<Date>> = runners.iter().map(|runner| runner.window(first)).collect();
    let wanted: BTreeSet<Date> = windows.iter().flatten().copied().collect();
    let Some(document) = wave.documents.first().filter(|_| !wanted.is_empty()) else {
        return Ok(0);
    };
    let split = splits.unread_before(first);
    let on_another_scale = |date: &Date| split.filter(|split| *date < split.first_day);
    let mut readable = Vec::new();
    for date in &wanted {
        if on_another_scale(date).is_none() && usable(input, document, *date)? {
            readable.push(*date);
        }
    }
    let mut clock = Clock::new(run_source(input, wave.documents)?, readable.iter().copied());
    let leaders = leaders(runners);
    for date in wanted {
        let day = match readable.contains(&date) {
            true => opened(&mut clock, date, stop)?,
            false => None,
        };
        let within = |place: usize| windows[place].contains(&date);
        let mut reads = reads(runners, &leaders, within)?;
        if let Some(day) = &day {
            each(&mut reads, wave.threads, |read| {
                let dates = Arc::clone(&read.dates);
                read.read = day_range(&read.setup, Arc::clone(day), VixDay::Missing, dates)?;
                Ok(())
            })?;
        }
        for (place, runner) in runners.iter_mut().enumerate() {
            if !within(place) {
                continue;
            }
            if let Some(split) = on_another_scale(&date) {
                let refused = vec![unread(split)];
                runner.past.read(date, WindowDay::NotBacktestable(refused));
                continue;
            }
            let shared = reads.iter().find(|read| read.leader == leaders[place]);
            let read = shared.map_or(WindowDay::Read(None), |read| read.read.clone());
            runner.past.read(date, read);
        }
    }
    Ok(clock.days_opened_cold())
}
