use super::step::ViewPart;
use super::walk::DayPart;
use crate::clock::ClockError;
use crate::clock::sources::SourceDays;
use crate::results::ResultsError;
use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use time::Date;

pub struct Both<A, B> {
    first: A,
    second: B,
    first_dates: BTreeSet<Date>,
    second_dates: BTreeSet<Date>,
}

impl<A: ViewPart, B: ViewPart> Both<A, B> {
    pub fn new(first: A, second: B) -> Self {
        let first_dates = first.dates().into_iter().collect();
        let second_dates = second.dates().into_iter().collect();
        Self {
            first,
            second,
            first_dates,
            second_dates,
        }
    }
}

impl<A: ViewPart, B: ViewPart> DayPart for Both<A, B> {
    fn read_day(&mut self, day: &Arc<SourceDays>) {
        let date = day.date();
        if self.first_dates.contains(&date) {
            self.first.read_day(day);
        }
        if self.second_dates.contains(&date) {
            self.second.read_day(day);
        }
    }

    fn not_opened(&mut self, date: Date, error: &ClockError) {
        if self.first_dates.contains(&date) {
            self.first.not_opened(date, error);
        }
        if self.second_dates.contains(&date) {
            self.second.not_opened(date, error);
        }
    }
}

impl<A: ViewPart, B: ViewPart> ViewPart for Both<A, B> {
    fn dates(&self) -> Vec<Date> {
        self.first_dates
            .union(&self.second_dates)
            .copied()
            .collect()
    }

    fn write(self, view: &Path) -> Result<(), ResultsError> {
        self.first.write(view)?;
        self.second.write(view)
    }
}
