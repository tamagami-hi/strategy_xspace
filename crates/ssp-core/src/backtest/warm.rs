use super::input::RunError;
use super::threads::each;
use crate::clock::{Clock, ClockError, Opens};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use time::Date;

pub(super) trait Warms<D>: Send {
    fn short(&self) -> bool;
    fn take(&mut self, date: Date, opened: &Result<Arc<D>, String>);
}

pub(super) fn walk<S: Opens + Clone, W: Warms<S::Day>>(
    source: &S,
    newest_first: &[Date],
    warmers: &mut [W],
    threads: usize,
    stop: &AtomicBool,
) -> Result<(), RunError> {
    for &date in newest_first {
        if !warmers.iter().any(W::short) {
            break;
        }
        if stop.load(Ordering::Relaxed) {
            return Err(RunError::Stopped);
        }
        let mut clock = Clock::new(source.clone(), [date]);
        let opened = match clock.next_day_or_stop(stop).map(|(_, opened)| opened) {
            None | Some(Err(ClockError::Stopped)) => return Err(RunError::Stopped),
            Some(Err(error @ ClockError::Prefetch(_))) => {
                let cause = error.to_string();
                return Err(RunError::DayFailed { date, cause });
            }
            Some(opened) => opened.map_err(|error| error.to_string()),
        };
        each(warmers, threads, |warmer| {
            warmer.take(date, &opened);
            Ok(())
        })?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/warm.rs"]
mod tests;
