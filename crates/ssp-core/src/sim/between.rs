use super::quote::{Instrument, Quote, Quotes};
use crate::results::fills::Side;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Between {
    pub from: u64,
    pub fraction: f64,
}

impl Between {
    pub fn crossing(from: u64, before: f64, now: f64) -> Option<Self> {
        let crossed = before == 0.0 || (before < 0.0) != (now < 0.0);
        if !before.is_finite() || !now.is_finite() || !crossed || before == now {
            return None;
        }
        let fraction = before / (before - now);
        (0.0..=1.0)
            .contains(&fraction)
            .then_some(Self { from, fraction })
    }

    pub(super) fn quote(
        self,
        quotes: &impl Quotes,
        (instrument, held): (&Instrument, Side),
        now: Option<Quote>,
    ) -> Option<Quote> {
        let now = now?;
        let from = quotes.held_at(instrument, self.from, held)?.ltp?;
        let to = now.ltp?;
        let moved = self.fraction * (to - from) as f64;
        let price = (from as f64 + moved).round() as i64;
        Some(Quote {
            ltp: Some(price),
            ..now
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/between.rs"]
mod tests;
