use crate::archive::chain::columns::Side;
use crate::whatif::average::Moment;
use crate::whatif::cut::Cut;
use crate::whatif::growth::Growth;
use crate::whatif::rules::{Alone, Dials, Rule, predict};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Premium {
    pub worth: f64,
    pub time: f64,
}

#[derive(Debug, Clone, Copy)]
pub struct Still<'a> {
    cut: &'a Cut,
    rule: Rule,
}

impl<'a> Still<'a> {
    pub fn new(cut: &'a Cut, rule: Rule) -> Self {
        Self { cut, rule }
    }

    pub fn with_a_bend(cut: &'a Cut, bend: Option<Growth>) -> Self {
        let alone = Alone {
            bend,
            ..Alone::NOTHING
        };
        Self::new(cut, Rule::Blend(Dials { alone, answer: 0.0 }))
    }

    pub fn premium(&self, side: Side, strike: f64) -> Option<Premium> {
        let above = self.cut.settles_at() - strike;
        let worth = match side {
            Side::Call => above.max(0.0),
            Side::Put => (-above).max(0.0),
        };
        let price = self.price(self.cut.moment, side, strike)?;
        Some(Premium {
            worth,
            time: price - worth,
        })
    }

    pub fn takes(&self, standing: Moment, side: Side, strike: f64) -> Option<f64> {
        let now = self.price(self.cut.moment, side, strike)?;
        Some(now - self.price(standing, side, strike)?)
    }

    fn price(&self, at: Moment, side: Side, strike: f64) -> Option<f64> {
        predict(self.cut, self.rule, at, side, strike)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/still.rs"]
mod tests;
