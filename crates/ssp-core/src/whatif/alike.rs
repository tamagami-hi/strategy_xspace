use crate::whatif::days::TradingDays;
use crate::whatif::known::{Known, NotKnown};
use crate::whatif::past_table::{DayThen, PastTable};

pub const LEAST_PAST_DAYS: usize = 100;
const WIDTH: f64 = 0.2;
pub(super) const COUNTS_FROM: f64 = 0.01;
pub(super) const SEVERAL_LEFT: usize = 2;
const PERCENT: f64 = 100.0;

pub fn weight(now: f64, then: f64) -> f64 {
    (-((now / then).ln() / WIDTH).powi(2) / 2.0).exp()
}

#[derive(Debug, Clone, Copy)]
pub struct Alike<'a> {
    pub day: DayThen<'a>,
    pub weight: f64,
}

pub fn days_alike<'a>(
    known: &Known,
    past: &'a PastTable,
    trading: &TradingDays,
) -> impl Iterator<Item = Alike<'a>> {
    let left = known.day().days_left.min(SEVERAL_LEFT);
    let (minute, now) = (known.minute(), known.india_vix());
    let is_steady = known.vix_is_steady();
    let same_left = past
        .days_before(known.date())
        .filter(move |day| usize::from(day.days_left()).min(SEVERAL_LEFT) == left);
    same_left.filter_map(move |day| {
        let then = match is_steady {
            true => day.vix_x100(minute),
            false => {
                let evening = day.day_before();
                let evening =
                    evening.filter(|held| trading.before(day.date()) == Some(held.date()));
                evening?.last_vix_x100()
            }
        };
        let weight = weight(now?, then? / PERCENT);
        Some(Alike { day, weight })
    })
}

pub fn enough_past(
    known: &Known,
    past: &PastTable,
    trading: &TradingDays,
) -> Result<usize, NotKnown> {
    let alike = days_alike(known, past, trading);
    let count = alike.filter(|held| held.weight >= COUNTS_FROM).count();
    match count < LEAST_PAST_DAYS {
        true => Err(NotKnown::FewPastDays(count)),
        false => Ok(count),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/alike.rs"]
mod tests;
