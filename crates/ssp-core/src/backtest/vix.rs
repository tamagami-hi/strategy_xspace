use super::input::{DAY_BUDGET_BYTES, LeftOut, RunError};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::candles::stock_vix::CandleVix;
use crate::clock::sources::SourceDays;
use crate::clock::{Clock, ClockError, DaySource, Opens};
use crate::spec::document::{Document, Underlying as Traded};
use crate::spec::expr_texts::programs;
use crate::store::day_source::{StoreAccess, StoredDaySource};
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::Date;

pub const CANONICAL_SOURCE: &str = "NIFTY";

#[derive(Debug)]
pub enum VixSource {
    Own,
    Other(Option<Clock<VixDays>>),
}

#[derive(Debug)]
pub enum VixDays {
    Archive(DaySource),
    Stored(StoredDaySource),
}

impl Opens for VixDays {
    type Day = DayColumns;

    fn open(&self, date: Date) -> Result<DayColumns, ClockError> {
        match self {
            Self::Archive(source) => source.open(date),
            Self::Stored(source) => source.open(date),
        }
    }
}

impl VixSource {
    pub fn new(
        archive: &Path,
        store: Option<&StoreAccess>,
        traded: &str,
        origin: Option<&str>,
        dates: &[Date],
        own_chain: bool,
    ) -> Self {
        let name = origin.unwrap_or(CANONICAL_SOURCE);
        if name == traded && own_chain {
            return Self::Own;
        }
        Self::Other(Underlying::from_name(name).map(|underlying| {
            let source = DaySource {
                archive: archive.to_path_buf(),
                underlying,
                columns: Vec::new(),
                day_budget_bytes: DAY_BUDGET_BYTES,
            };
            let days = match store {
                Some(store) => VixDays::Stored(StoredDaySource {
                    source,
                    store: store.clone(),
                }),
                None => VixDays::Archive(source),
            };
            Clock::new(days, dates.iter().copied())
        }))
    }

    pub fn days_opened_cold(&self) -> u32 {
        match self {
            Self::Other(Some(clock)) => clock.days_opened_cold(),
            Self::Own | Self::Other(None) => 0,
        }
    }

    pub fn next_sources(
        &mut self,
        own: Option<&Arc<SourceDays>>,
        stop: &AtomicBool,
    ) -> Result<VixDay, RunError> {
        let opened = match self {
            Self::Own => {
                return Ok(own.map_or(VixDay::Missing, |day| VixDay::Sources(Arc::clone(day))));
            }
            Self::Other(clock) => clock
                .as_mut()
                .and_then(|clock| clock.next_day_or_stop(stop)),
        };
        match opened {
            None => Ok(VixDay::Missing),
            Some((_, Ok(day))) => Ok(VixDay::Chain(day)),
            Some((date, Err(error))) => {
                LeftOut::of_failed_open(date, error).map(|_| VixDay::Missing)
            }
        }
    }
}

#[derive(Debug, Clone)]
pub enum VixDay {
    Missing,
    Chain(Arc<DayColumns>),
    Sources(Arc<SourceDays>),
}

impl VixDay {
    pub fn of(day: Option<Arc<DayColumns>>) -> Self {
        day.map_or(Self::Missing, Self::Chain)
    }

    fn read(&self) -> Option<Read<'_>> {
        match self {
            Self::Missing => None,
            Self::Chain(day) => Some(Read::Columns(day)),
            Self::Sources(day) => match day.candle_vix() {
                Some(vix) => Some(Read::Candles(vix)),
                None => day.chain().map(Read::Columns),
            },
        }
    }

    pub fn at_or_before(&self, second: u64) -> Option<i64> {
        match self.read()? {
            Read::Columns(day) => day.vix(day.at_or_before(second)?),
            Read::Candles(vix) => vix.at_or_before(second),
        }
    }

    pub fn frame_at_or_before(&self, second: u64) -> Option<u64> {
        match self.read()? {
            Read::Columns(day) => Some(day.second(day.at_or_before(second)?)),
            Read::Candles(_) => None,
        }
    }

    pub fn first_from(&self, second: u64) -> Option<(u64, Option<i64>)> {
        match self.read()? {
            Read::Columns(day) => {
                let frame = day.first_from(second);
                (frame < day.len()).then(|| (day.second(frame), day.vix(frame)))
            }
            Read::Candles(vix) => vix.first_from(second),
        }
    }

    pub fn last_before(&self, second: u64) -> Option<i64> {
        match self.read()? {
            Read::Columns(day) => day.vix(day.first_from(second).checked_sub(1)?),
            Read::Candles(vix) => vix.last_before(second),
        }
    }
}

pub(super) fn vix_from_own_day(document: &Document) -> bool {
    super::matrix::needs_chain(document)
}

pub(super) fn vix_origin(document: &Document) -> Option<&str> {
    document.filters.vix.as_ref()?.origin.as_deref()
}

pub fn reads_vix(document: &Document) -> bool {
    document.filters.vix.is_some()
        || programs(document)
            .iter()
            .any(|program| !program.vix_origins().is_empty())
}

pub fn reads_india_vix_file(document: &Document) -> bool {
    let traded = super::matrix::name(document);
    match &document.underlying {
        Traded::Stock { .. } => reads_vix(document),
        Traded::Index { .. } => programs(document)
            .iter()
            .flat_map(|program| program.vix_origins().to_vec())
            .chain(document.filters.vix.as_ref().map(|vix| vix.origin.clone()))
            .flatten()
            .any(|origin| origin != traded),
    }
}

enum Read<'a> {
    Columns(&'a DayColumns),
    Candles(&'a CandleVix),
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/vix.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_vix.rs"]
mod candle_tests;
