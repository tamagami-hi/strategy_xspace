use super::input::DAY_BUDGET_BYTES;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::clock::{Clock, DaySource};
use std::path::Path;
use std::sync::Arc;
use time::Date;

pub const CANONICAL_SOURCE: &str = "NIFTY";

#[derive(Debug)]
pub enum VixSource {
    Own,
    Other(Option<Clock>),
}

impl VixSource {
    pub fn new(archive: &Path, traded: Underlying, origin: Option<&str>, dates: &[Date]) -> Self {
        let name = origin.unwrap_or(CANONICAL_SOURCE);
        if name == traded.name() {
            return Self::Own;
        }
        Self::Other(Underlying::from_name(name).map(|underlying| {
            let source = DaySource {
                archive: archive.to_path_buf(),
                underlying,
                columns: Vec::new(),
                day_budget_bytes: DAY_BUDGET_BYTES,
            };
            Clock::new(source, dates.iter().copied())
        }))
    }

    pub fn next_day(&mut self, own: Option<&Arc<DayColumns>>) -> VixDay {
        let day = match self {
            Self::Own => own.map(Arc::clone),
            Self::Other(clock) => clock
                .as_mut()
                .and_then(Clock::next_day)
                .and_then(|(_, opened)| opened.ok()),
        };
        VixDay { day }
    }
}

#[derive(Debug)]
pub struct VixDay {
    day: Option<Arc<DayColumns>>,
}

impl VixDay {
    pub fn of(day: Option<Arc<DayColumns>>) -> Self {
        Self { day }
    }

    pub fn at_or_before(&self, second: u64) -> Option<i64> {
        let day = self.day.as_deref()?;
        day.vix(day.at_or_before(second)?)
    }

    pub fn first_from(&self, second: u64) -> Option<(u64, Option<i64>)> {
        let day = self.day.as_deref()?;
        let frame = day.first_from(second);
        (frame < day.len()).then(|| (day.second(frame), day.vix(frame)))
    }

    pub fn last_before(&self, second: u64) -> Option<i64> {
        let day = self.day.as_deref()?;
        day.vix(day.first_from(second).checked_sub(1)?)
    }
}
