use crate::whatif::past_table::PastTable;
use crate::whatif::shares::{MoverMinute, WeightLists};
use std::collections::BTreeMap;
use std::sync::Arc;
use time::Date;

const FIRST: usize = 5;
const LAST: usize = 360;
const EVERY: usize = 5;
const DAYS_BACK: usize = 20;
const LEAST_BACK: usize = 14;
const LONGEST_BACK: i64 = 45;

#[derive(Debug, Clone, PartialEq)]
struct Moved {
    date: Date,
    weight: Option<f64>,
    logs: Vec<f32>,
    squares: Option<[f64; 2]>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Mover {
    pub name: String,
    days: Vec<Moved>,
    lists: Option<Arc<WeightLists>>,
}

fn squares(logs: impl Iterator<Item = f64>) -> Option<f64> {
    let logs: Vec<f64> = logs.collect();
    let sum: f64 = logs.windows(2).map(|two| (two[1] - two[0]).powi(2)).sum();
    (!sum.is_nan() && logs.len() == (LAST - FIRST) / EVERY + 1).then_some(sum)
}

fn marks() -> impl Iterator<Item = usize> {
    (FIRST..=LAST).step_by(EVERY)
}

impl Mover {
    pub fn of(name: &str, rows: &[MoverMinute], table: &PastTable) -> Self {
        let every = Date::MAX;
        let index: BTreeMap<Date, f64> = table
            .days_before(every)
            .filter_map(|day| {
                let opens = day.minutes().start;
                let of = |at: usize| Some(day.spot_paise(opens + u16::try_from(at).ok()?)?.ln());
                let logs = marks().map(|at| of(at).unwrap_or(f64::NAN));
                Some((day.date(), squares(logs)?))
            })
            .collect();
        let days = rows.chunk_by(|a, b| a.date == b.date && a.minute + 1 == b.minute);
        let days = days.map(|day| {
            let first = day.iter().find_map(|row| row.level).unwrap_or(f64::NAN);
            let level = |row: &MoverMinute| {
                row.level
                    .map_or(f32::NAN, |level| (level / first).ln() as f32)
            };
            let logs: Vec<f32> = day.iter().map(level).collect();
            let own = marks().map_while(|at| logs.get(at).copied().map(f64::from));
            let own = squares(own);
            let squares = own.zip(index.get(&day[0].date).copied());
            Moved {
                date: day[0].date,
                weight: day[0].weight,
                squares: squares.map(|(own, index)| [own, index]),
                logs,
            }
        });
        Self {
            name: name.to_string(),
            days: days.collect(),
            lists: None,
        }
    }

    pub fn by_the_lists(self, lists: &Arc<WeightLists>) -> Self {
        Self {
            lists: Some(Arc::clone(lists)),
            ..self
        }
    }

    fn day(&self, date: Date) -> Option<&Moved> {
        let at = self.days.binary_search_by_key(&date, |day| day.date).ok()?;
        self.days.get(at)
    }

    pub fn weight(&self, date: Date) -> Option<f64> {
        match self.day(date) {
            Some(day) => day.weight,
            None => self.lists.as_ref()?.weight_of(&self.name, date),
        }
    }

    pub fn moved(&self, date: Date, (from, to): (usize, usize)) -> Option<f64> {
        let logs = &self.day(date)?.logs;
        let moved = f64::from(*logs.get(to)?) - f64::from(*logs.get(from)?);
        (!moved.is_nan()).then_some(moved)
    }

    pub fn priced_until(&self, date: Date) -> Option<Date> {
        let before = self.days.partition_point(|day| day.date < date);
        let mut priced = self.days[..before].iter().rev();
        priced.find(|day| day.squares.is_some()).map(|day| day.date)
    }

    pub fn sizes_apart(&self) -> Option<[f64; 2]> {
        let last = self.days.last()?.date;
        let before = self.days.get(self.days.len().checked_sub(DAYS_BACK)?)?.date;
        Some([
            self.relative_size(before)?,
            self.relative_size(last.next_day()?)?,
        ])
    }

    pub fn relative_size(&self, date: Date) -> Option<f64> {
        let before = self.days.partition_point(|day| day.date < date);
        let back = &self.days[before.saturating_sub(DAYS_BACK)..before];
        let lately = |day: &&Moved| (date - day.date).whole_days() <= LONGEST_BACK;
        let held = back.iter().filter(lately).filter_map(|day| day.squares);
        let held: Vec<[f64; 2]> = held.collect();
        let sum = |of: usize| held.iter().map(|squares| squares[of]).sum::<f64>();
        let ratio = (sum(0) / sum(1)).sqrt();
        (held.len() >= LEAST_BACK && ratio.is_finite() && ratio > 0.0).then_some(ratio)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/mover.rs"]
pub(crate) mod tests;
