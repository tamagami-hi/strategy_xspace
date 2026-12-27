use crate::archive::chain::assembly::ChainIdentity;
use crate::archive::layout::Underlying;
use crate::live::minute::Minute;
use crate::whatif::cut::Prices;
use crate::whatif::played::{Closes, PlayedDay, rupees};
use crate::whatif::spot::MINUTE;
use std::collections::BTreeMap;
use std::sync::Arc;
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayOf {
    pub underlying: Underlying,
    pub date: Date,
    pub expiry: Date,
    pub open: u64,
    pub close: u64,
}

impl DayOf {
    pub fn identity(&self) -> ChainIdentity {
        ChainIdentity {
            underlying: self.underlying,
            date: self.date,
            expiry_date: self.expiry,
            axis_untrusted: false,
            duplicates: 0,
            refused_frames: 0,
        }
    }

    pub fn ends_a_minute(&self, second: u64) -> bool {
        let is_within = self.open < second && second <= self.close;
        is_within && (second - self.open).is_multiple_of(MINUTE)
    }
}

#[derive(Debug, Clone)]
pub struct RunningDay {
    of: DayOf,
    minutes: BTreeMap<u64, Arc<Minute>>,
}

impl RunningDay {
    pub fn begun(of: DayOf) -> Self {
        Self {
            of,
            minutes: BTreeMap::new(),
        }
    }

    pub fn of(&self) -> &DayOf {
        &self.of
    }

    pub fn add(&mut self, minute: Minute) -> bool {
        let ends = minute.ends;
        let is_new = self.of.ends_a_minute(ends) && !self.minutes.contains_key(&ends);
        if is_new {
            self.minutes.insert(ends, Arc::new(minute));
        }
        is_new
    }

    pub fn minute(&self, ends: u64) -> Option<&Arc<Minute>> {
        self.minutes.get(&ends)
    }

    pub fn minutes(&self) -> impl DoubleEndedIterator<Item = &Arc<Minute>> {
        self.minutes.values()
    }

    pub fn newest(&self) -> Option<u64> {
        self.minutes.last_key_value().map(|(ends, _)| *ends)
    }

    pub fn missing(&self, until: u64) -> Vec<u64> {
        let last = until.min(self.of.close);
        let ends = (self.of.open + MINUTE..=last).step_by(MINUTE as usize);
        ends.filter(|ends| !self.minutes.contains_key(ends))
            .collect()
    }
}

impl PlayedDay for RunningDay {
    fn date(&self) -> Date {
        self.of.date
    }

    fn expiry(&self) -> Option<Date> {
        Some(self.of.expiry)
    }

    fn opened(&self, open: u64) -> Option<f64> {
        rupees(self.minute(open + MINUTE)?.opened)
    }

    fn closes(&self, ends: u64) -> Closes {
        self.minute(ends)
            .map_or_else(Closes::default, |minute| Closes {
                index: rupees(minute.index),
                vix: rupees(minute.vix),
            })
    }

    fn traded(&self, _: u64, ends: u64) -> Option<Prices> {
        Some(self.minute(ends)?.prices())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/live/day.rs"]
mod tests;
