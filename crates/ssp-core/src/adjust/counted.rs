use crate::backtest::input::LeftOut;
use crate::results::daily::DailyRow;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct CountedOn(BTreeMap<Date, Date>);

pub static OWN_DAYS: CountedOn = CountedOn(BTreeMap::new());

impl CountedOn {
    pub fn of(left_out: &[LeftOut]) -> Self {
        let counted = left_out.iter();
        Self(
            counted
                .filter_map(|out| Some((out.date, out.counted_on?)))
                .collect(),
        )
    }

    pub fn date_of(&self, date: Date) -> Date {
        self.0.get(&date).copied().unwrap_or(date)
    }

    pub fn dates_of(&self, kept: &BTreeSet<Date>) -> BTreeSet<Date> {
        let earlier = self.0.iter().filter(|(_, on)| kept.contains(on));
        let earlier = earlier.map(|(date, _)| *date);
        kept.iter().copied().chain(earlier).collect()
    }

    pub(super) fn entered<'d>(&self, day: &'d DailyRow, days: &'d [DailyRow]) -> Cow<'d, DailyRow> {
        let counted = self.0.iter().filter(|(_, on)| **on == day.date);
        let mut rows = counted.filter_map(|(date, _)| days.iter().find(|row| row.date == *date));
        match rows.find(|row| row.first_entry_ts.is_some()) {
            None => Cow::Borrowed(day),
            Some(first) => Cow::Owned(DailyRow {
                first_entry_ts: first.first_entry_ts,
                vix_entry: first.vix_entry,
                regime_labels: first.regime_labels.clone(),
                ..day.clone()
            }),
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/counted.rs"]
mod tests;
