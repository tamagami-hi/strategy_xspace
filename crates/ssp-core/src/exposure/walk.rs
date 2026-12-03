use crate::clock::sources::SourceDays;
use crate::clock::{Clock, ClockError, Opens};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use time::Date;

pub trait DayPart {
    fn read_day(&mut self, day: &Arc<SourceDays>);
    fn not_opened(&mut self, date: Date, error: &ClockError);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("the walk was stopped before its last day")]
pub struct Stopped;

impl<P: DayPart> DayPart for [P] {
    fn read_day(&mut self, day: &Arc<SourceDays>) {
        for part in self {
            part.read_day(day);
        }
    }

    fn not_opened(&mut self, date: Date, error: &ClockError) {
        for part in self {
            part.not_opened(date, error);
        }
    }
}

pub fn walk<S, P>(
    source: S,
    dates: Vec<Date>,
    part: &mut P,
    progress: &mut dyn FnMut(usize, usize),
    stop: &AtomicBool,
) -> Result<(), Stopped>
where
    S: Opens<Day = SourceDays>,
    P: DayPart + ?Sized,
{
    let total = dates.len();
    let mut clock = Clock::new(source, dates);
    let mut done = 0;
    while let Some((date, opened)) = clock.next_day_or_stop(stop) {
        if stop.load(Ordering::Relaxed) {
            return Err(Stopped);
        }
        match opened {
            Ok(day) => part.read_day(&day),
            Err(error) => part.not_opened(date, &error),
        }
        done += 1;
        progress(done, total);
    }
    Ok(())
}
