use crate::whatif::peak::{Peaks, Reached};
use crate::whatif::price::Contract;
use crate::whatif::spot::MINUTE;
use crate::whatif::typed::Trade;

pub const FIRST_QUARTER: u64 = 15 * MINUTE;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Seen {
    pub now: Option<Trade>,
    pub highest: Option<Reached>,
    pub higher_before: Option<Reached>,
}

impl Peaks<'_> {
    pub fn seen(&self, legs: &[Contract]) -> Seen {
        let (open, now) = (self.known.hours().open, self.known.second());
        let half_past_nine = open + FIRST_QUARTER;
        let highest = self.highest(legs, half_past_nine + 1);
        let before = self.highest_until(legs, half_past_nine);
        let least = highest.map_or(i64::MIN, |highest| highest.paise);
        let each = |leg: &Contract| Some(self.highest(&[*leg], now)?.paise);
        Seen {
            now: Trade::of(legs.iter().map(each)),
            highest,
            higher_before: before.filter(|before| before.paise > least),
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/highest.rs"]
mod tests;
