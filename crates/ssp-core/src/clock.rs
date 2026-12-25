mod opening;
pub mod replay;
pub mod sources;

use crate::archive::chain::columns::Column;
use crate::archive::chain::day::DayColumns;
use crate::archive::chain::header::IST;
use crate::archive::chain::once::open_day;
use crate::archive::chain::plan::files_of_day;
use crate::archive::error::{DayError, FileError};
use crate::archive::layout::Underlying;
use crate::calendar::days::UNTRUSTED_AXIS;
use crate::candles::path_source::PathDayError;
use opening::Opening;
use std::any::Any;
use std::collections::VecDeque;
use std::ops::Range;
use std::path::PathBuf;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Weak};
use time::{Date, PrimitiveDateTime, Time};

pub const OPENING_SECONDS: u64 = 300;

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
    #[error("the day's prefetch panicked: {0}")]
    Prefetch(String),
    #[error("the run was stopped while the day opened")]
    Stopped,
    #[error("{UNTRUSTED_AXIS}")]
    UntrustedAxis,
    #[error(transparent)]
    Candles(#[from] PathDayError),
}

impl ClockError {
    pub fn is_failure(&self) -> bool {
        match self {
            Self::Candles(error) => error.is_failure(),
            _ => matches!(
                self,
                Self::Prefetch(_)
                    | Self::Day(DayError::Listing(_))
                    | Self::Day(DayError::FileRefused {
                        error: FileError::Read(_) | FileError::Disk(_),
                        ..
                    })
            ),
        }
    }
}

pub trait Opens: Send + Sync + 'static {
    type Day: Send + Sync + std::fmt::Debug + 'static;

    fn open(&self, date: Date) -> Result<Self::Day, ClockError>;
}

pub type Opened<D = DayColumns> = Result<Arc<D>, ClockError>;

#[derive(Debug)]
pub struct Clock<S: Opens = DaySource> {
    source: Arc<S>,
    days: VecDeque<Date>,
    current: Weak<S::Day>,
    prefetch: Option<Opening<S::Day>>,
    started: bool,
    cold: u32,
}

impl<S: Opens> Clock<S> {
    pub fn new(source: S, days: impl IntoIterator<Item = Date>) -> Self {
        Self {
            source: Arc::new(source),
            days: days.into_iter().collect(),
            current: Weak::new(),
            prefetch: None,
            started: false,
            cold: 0,
        }
    }

    pub fn next_day(&mut self) -> Option<(Date, Opened<S::Day>)> {
        self.next_day_or_stop(&AtomicBool::new(false))
    }

    pub fn next_day_or_stop(&mut self, stop: &AtomicBool) -> Option<(Date, Opened<S::Day>)> {
        let date = self.days.pop_front()?;
        let opening = match self.prefetch.take() {
            Some(prefetch) if prefetch.date == date => prefetch,
            _ => {
                self.cold += u32::from(self.started);
                Opening::start(&self.source, date)
            }
        };
        self.started = true;
        let opened = opening.wait(stop).map(Arc::new);
        let stopped = matches!(opened, Err(ClockError::Stopped));
        let previous_released = self.current.strong_count() == 0;
        self.current = opened.as_ref().map(Arc::downgrade).unwrap_or_default();
        if previous_released
            && !stopped
            && let Some(&next) = self.days.front()
        {
            self.prefetch = Some(Opening::start(&self.source, next));
        }
        Some((date, opened))
    }

    pub fn days_opened_cold(&self) -> u32 {
        self.cold
    }

    pub fn open_days(&self) -> usize {
        usize::from(self.current.strong_count() > 0) + usize::from(self.prefetch.is_some())
    }
}

impl Opens for DaySource {
    type Day = DayColumns;

    fn open(&self, date: Date) -> Result<DayColumns, ClockError> {
        let read = open_day(
            files_of_day(&self.archive, self.underlying, date)?,
            &self.columns,
            self.day_budget_bytes,
        )?;
        within_budget(read.heap_bytes(), self.day_budget_bytes)?;
        Ok(read.build()?)
    }
}

pub fn panic_text(payload: &(dyn Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "a panic without a message".to_string())
}

pub(crate) fn within_budget(bytes: usize, budget: usize) -> Result<(), ClockError> {
    if bytes > budget {
        return Err(ClockError::OverBudget { bytes, budget });
    }
    Ok(())
}

pub fn session_frames(day: &DayColumns, open: Time, close: Time) -> Range<usize> {
    let first = day.first_from(unix_second(day.date(), open));
    let end = day.first_from(unix_second(day.date(), close));
    first..end.max(first)
}

pub fn opening_frames(day: &DayColumns, inside: Range<usize>) -> Range<usize> {
    if inside.is_empty() {
        return inside;
    }
    let end = day.first_from(day.second(inside.start) + OPENING_SECONDS);
    inside.start..end.min(inside.end)
}

pub fn ist_date(second: u64) -> Option<Date> {
    let second = i64::try_from(second).ok()?;
    let instant = time::OffsetDateTime::from_unix_timestamp(second).ok()?;
    Some(instant.to_offset(IST).date())
}

pub fn unix_second(date: Date, time: Time) -> u64 {
    PrimitiveDateTime::new(date, time)
        .assume_offset(IST)
        .unix_timestamp() as u64
}

#[cfg(test)]
#[path = "../../../tests/unit/core/clock.rs"]
mod tests;
