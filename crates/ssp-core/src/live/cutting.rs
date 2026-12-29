use crate::live::day::DayOf;
use crate::live::minute::{Minute, Source};
use crate::live::rows::{Newest, Row};
use crate::whatif::spot::MINUTE;
use std::collections::BTreeMap;

const OUT_OF_ORDER: u64 = MINUTE;
pub(super) const HEARD_WITHIN: u64 = 5;

pub(super) type Order = (u64, u32, u64);

pub(super) struct Cutting {
    source: Source,
    rows: BTreeMap<u64, (Order, Row)>,
    before: Option<Row>,
    cut_until: u64,
    late_rows: u64,
    made: Vec<Minute>,
}

fn was_heard_throughout(of: &DayOf, ends: u64, before: Option<&Row>, rows: &[Row]) -> bool {
    let begins = ends - MINUTE;
    let (from, first_within) = match begins == of.open {
        true => (begins, 0),
        false => match before.map(Row::second) {
            Some(second) if second + HEARD_WITHIN >= begins => (second, HEARD_WITHIN),
            _ => return false,
        },
    };
    let is_there = rows.first().is_some_and(|row| {
        row.second() - from <= first_within && (begins != of.open || row.spot.is_some())
    });
    let is_priced = rows
        .last()
        .is_some_and(|row| row.spot.is_some() && !row.strikes.is_empty());
    let after = rows.iter().skip(1).map(Row::second).chain([ends]);
    let seconds = rows.iter().map(Row::second);
    is_there
        && is_priced
        && seconds
            .zip(after)
            .all(|(one, next)| next - one <= HEARD_WITHIN)
}

impl Cutting {
    pub(super) fn of(source: Source) -> Self {
        Self {
            source,
            rows: BTreeMap::new(),
            before: None,
            cut_until: 0,
            late_rows: 0,
            made: Vec::new(),
        }
    }

    pub(super) fn late_rows(&self) -> u64 {
        self.late_rows
    }

    pub(super) fn newest_row(&self) -> Option<&Row> {
        let held = self.rows.last_key_value().map(|(_, (_, row))| row);
        held.or(self.before.as_ref())
    }

    pub(super) fn newest(&self) -> Option<Newest> {
        self.newest_row().map(Row::newest)
    }

    pub(super) fn made(&mut self) -> Vec<Minute> {
        std::mem::take(&mut self.made)
    }

    pub(super) fn wants(&mut self, of: &DayOf, second: u64) -> bool {
        let is_of_the_day = (of.open..=of.close).contains(&second);
        let is_late = is_of_the_day && second < self.cut_until;
        self.late_rows += u64::from(is_late);
        is_of_the_day && !is_late
    }

    pub(super) fn take(&mut self, of: &DayOf, order: Order, row: Row) {
        let second = row.second();
        let is_older = |held: &(Order, Row)| held.0 > order;
        if !self.rows.get(&second).is_some_and(is_older) {
            self.rows.insert(second, (order, row));
        }
        self.cut(of, second.saturating_sub(OUT_OF_ORDER));
    }

    fn cut(&mut self, of: &DayOf, until: u64) {
        while let Some((first, _)) = self.rows.first_key_value() {
            let ends = first - (first - of.open) % MINUTE + MINUTE;
            if ends > until {
                return;
            }
            let later = self.rows.split_off(&ends);
            let held = std::mem::replace(&mut self.rows, later);
            let rows: Vec<Row> = held.into_values().map(|(_, row)| row).collect();
            let before = self.before.as_ref();
            let is_whole = match self.source {
                Source::Recorder => true,
                Source::Line => was_heard_throughout(of, ends, before, &rows),
            };
            if is_whole {
                self.made
                    .extend(Minute::of_rows(of, (ends, self.source), &rows, before));
            }
            self.before = rows.into_iter().next_back();
            self.cut_until = ends;
        }
    }

    pub(super) fn cut_what_is_over(&mut self, of: &DayOf, over: u64) {
        let newest = self.rows.last_key_value().map_or(0, |(second, _)| *second);
        self.cut(of, newest.max(over));
    }
}
