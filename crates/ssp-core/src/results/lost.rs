use super::daily::{DailyRow, DayStatus};
use super::trades::Trade;
use std::collections::BTreeSet;
use std::ops::Bound::{Excluded, Included};
use time::Date;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LostDays {
    lost: BTreeSet<Date>,
    flat: BTreeSet<Date>,
    entered: BTreeSet<Date>,
}

impl LostDays {
    pub fn of<'a>(days: impl Iterator<Item = &'a DailyRow> + Clone, trades: &[Trade]) -> Self {
        let is_flat = |day: &&DailyRow| !day.status.is_gap() && day.status != DayStatus::Traded;
        let lost = days.clone().filter(|day| day.is_lost());
        Self {
            lost: lost.map(|day| day.date).collect(),
            flat: days.filter(is_flat).map(|day| day.date).collect(),
            entered: trades.iter().map(|trade| trade.entry_date).collect(),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.lost.is_empty()
    }

    pub fn contains(&self, date: Date) -> bool {
        self.lost.contains(&date)
    }

    pub fn unpriced_left_by(&self, entered: Date, date: Date) -> bool {
        if entered >= date {
            return false;
        }
        let Some(last) = self.lost.range(entered..date).next_back() else {
            return false;
        };
        let since = (Excluded(*last), Included(date));
        self.flat.contains(&date) || self.entered.range(since).next().is_some()
    }

    pub fn unpriced_closing(&self, entered: Date) -> Option<Date> {
        let lost = self.lost.range(entered..).copied();
        lost.take_while(|date| !self.unpriced_left_by(entered, *date))
            .last()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/lost.rs"]
mod tests;
