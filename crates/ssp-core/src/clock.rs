use crate::archive::chain::columns::Column;
use crate::archive::chain::day::DayColumns;
use crate::archive::chain::header::IST;
use crate::archive::chain::plan::{files_of_day, plan_day};
use crate::archive::error::DayError;
use crate::archive::layout::Underlying;
use std::collections::VecDeque;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::{Arc, Weak};
use std::thread::{self, JoinHandle};
use time::{Date, PrimitiveDateTime, Time};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DaySource {
    pub archive: PathBuf,
    pub underlying: Underlying,
    pub columns: Vec<Column>,
    pub day_budget_bytes: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ClockError {
    #[error(transparent)]
    Day(#[from] DayError),
    #[error("the day needs {bytes} bytes open, more than the {budget} a day may hold")]
    OverBudget { bytes: usize, budget: usize },
    #[error("the day's prefetch stopped before it finished")]
    Prefetch,
}

pub type Opened = Result<Arc<DayColumns>, ClockError>;

#[derive(Debug)]
struct Prefetch {
    date: Date,
    opening: JoinHandle<Opened>,
}

#[derive(Debug)]
pub struct Clock {
    source: Arc<DaySource>,
    days: VecDeque<Date>,
    current: Weak<DayColumns>,
    prefetch: Option<Prefetch>,
}

impl Clock {
    pub fn new(source: DaySource, days: impl IntoIterator<Item = Date>) -> Self {
        Self {
            source: Arc::new(source),
            days: days.into_iter().collect(),
            current: Weak::new(),
            prefetch: None,
        }
    }

    pub fn next_day(&mut self) -> Option<(Date, Opened)> {
        let date = self.days.pop_front()?;
        let opened = match self.prefetch.take() {
            Some(prefetch) if prefetch.date == date => {
                prefetch.opening.join().unwrap_or(Err(ClockError::Prefetch))
            }
            _ => open(&self.source, date),
        };
        let previous_released = self.current.strong_count() == 0;
        self.current = opened.as_ref().map(Arc::downgrade).unwrap_or_default();
        if previous_released && let Some(&next) = self.days.front() {
            let source = Arc::clone(&self.source);
            self.prefetch = Some(Prefetch {
                date: next,
                opening: thread::spawn(move || open(&source, next)),
            });
        }
        Some((date, opened))
    }

    pub fn open_days(&self) -> usize {
        usize::from(self.current.strong_count() > 0) + usize::from(self.prefetch.is_some())
    }
}

pub fn session_frames(day: &DayColumns, open: Time, close: Time) -> Range<usize> {
    let first = day.first_from(unix_second(day.date(), open));
    let end = day.first_from(unix_second(day.date(), close));
    first..end.max(first)
}

pub fn unix_second(date: Date, time: Time) -> u64 {
    PrimitiveDateTime::new(date, time)
        .assume_offset(IST)
        .unix_timestamp() as u64
}

fn open(source: &DaySource, date: Date) -> Opened {
    let plan = plan_day(
        files_of_day(&source.archive, source.underlying, date)?,
        &source.columns,
    )?;
    let bytes = plan.heap_bytes();
    if bytes > source.day_budget_bytes {
        return Err(ClockError::OverBudget {
            bytes,
            budget: source.day_budget_bytes,
        });
    }
    Ok(Arc::new(plan.build()?))
}

#[cfg(test)]
#[path = "../../../tests/unit/core/clock.rs"]
mod tests;
