use crate::whatif::past::{MARK_EVERY, PastMinute, Smile};
use std::ops::Range;
use time::Date;

#[derive(Debug, Clone, Default)]
pub struct PastTable {
    days: Vec<Held>,
    spot: Vec<f32>,
    vix: Vec<f32>,
    height_left: Vec<f32>,
    tilt: Vec<f32>,
    bend: Vec<f32>,
    gap: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq)]
struct Held {
    date: Date,
    expiry: Date,
    days_left: u16,
    opens: u16,
    minutes: Range<usize>,
    marks: usize,
}

#[derive(Debug, Clone, Copy)]
pub struct DayThen<'a> {
    table: &'a PastTable,
    held: &'a Held,
}

fn known(value: Option<f64>) -> f32 {
    value.map_or(f32::NAN, |value| value as f32)
}

impl PastTable {
    pub fn of(rows: &[PastMinute]) -> Self {
        let mut table = Self::default();
        table.add(rows);
        table
    }

    pub(super) fn add(&mut self, rows: &[PastMinute]) {
        let table = self;
        let paise = |value: Option<i64>| known(value.map(|value| value as f64));
        for day in rows.chunk_by(|a, b| a.date == b.date && a.minute + 1 == b.minute) {
            let from = table.spot.len();
            table.days.push(Held {
                date: day[0].date,
                expiry: day[0].expiry,
                days_left: day[0].days_left,
                opens: day[0].minute,
                minutes: from..from + day.len(),
                marks: table.gap.len(),
            });
            for row in day {
                table.spot.push(paise(row.spot_paise));
                table.vix.push(paise(row.vix_x100));
            }
            for row in day.iter().step_by(usize::from(MARK_EVERY)) {
                let of = |read: fn(&Smile) -> Option<f64>| known(row.smile.as_ref().and_then(read));
                table.height_left.push(of(|smile| Some(smile.height_left)));
                table.tilt.push(of(|smile| Some(smile.tilt)));
                table.bend.push(of(|smile| smile.bend));
                table.gap.push(known(row.gap));
            }
        }
    }

    pub fn day(&self, date: Date) -> Option<DayThen<'_>> {
        let mut up_to = self.days_before(date.next_day()?);
        up_to.next_back().filter(|day| day.date() == date)
    }

    pub fn days_before(&self, date: Date) -> impl DoubleEndedIterator<Item = DayThen<'_>> + Clone {
        let before = self.days.partition_point(|held| held.date < date);
        self.days[..before]
            .iter()
            .map(|held| DayThen { table: self, held })
    }

    pub fn bytes(&self) -> usize {
        let minutes = self.spot.len() + self.vix.len();
        let marks = self.height_left.len() + self.tilt.len() + self.bend.len() + self.gap.len();
        (minutes + marks) * size_of::<f32>() + self.days.len() * size_of::<Held>()
    }
}

impl DayThen<'_> {
    pub fn date(&self) -> Date {
        self.held.date
    }

    pub fn day_before(&self) -> Option<Self> {
        let at = self
            .table
            .days
            .partition_point(|held| held.date < self.held.date);
        let held = self.table.days[..at].last()?;
        Some(Self { held, ..*self })
    }

    pub fn last_vix_x100(&self) -> Option<f64> {
        let minutes = self.table.vix.get(self.held.minutes.clone())?;
        minutes.iter().rev().find_map(read)
    }

    pub fn expiry(&self) -> Date {
        self.held.expiry
    }

    pub fn days_left(&self) -> u16 {
        self.held.days_left
    }

    pub fn minutes(&self) -> Range<u16> {
        let count = u16::try_from(self.held.minutes.len()).unwrap_or(u16::MAX);
        self.held.opens..self.held.opens.saturating_add(count)
    }

    pub fn spot_paise(&self, minute: u16) -> Option<f64> {
        self.minute(&self.table.spot, minute)
    }

    pub fn vix_x100(&self, minute: u16) -> Option<f64> {
        self.minute(&self.table.vix, minute)
    }

    pub fn smile(&self, minute: u16) -> Option<Smile> {
        Some(Smile {
            height_left: self.mark(&self.table.height_left, minute)?,
            tilt: self.mark(&self.table.tilt, minute)?,
            bend: self.mark(&self.table.bend, minute),
        })
    }

    pub fn gap(&self, minute: u16) -> Option<f64> {
        self.mark(&self.table.gap, minute)
    }

    fn minute(&self, column: &[f32], minute: u16) -> Option<f64> {
        let at = usize::from(minute.checked_sub(self.held.opens)?);
        read(column.get(self.held.minutes.clone())?.get(at)?)
    }

    fn mark(&self, column: &[f32], minute: u16) -> Option<f64> {
        let held = self.minutes().contains(&minute);
        let since = minute.checked_sub(self.held.opens).filter(|_| held)?;
        let at = self.held.marks + usize::from(since / MARK_EVERY);
        read(column.get(at)?).filter(|_| since.is_multiple_of(MARK_EVERY))
    }
}

fn read(value: &f32) -> Option<f64> {
    (!value.is_nan()).then(|| f64::from(*value))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/past_table.rs"]
mod tests;
