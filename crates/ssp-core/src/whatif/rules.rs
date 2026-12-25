use crate::archive::chain::columns::Side;
use crate::greeks::black76;
use crate::whatif::average::{Moment, Settling};
use crate::whatif::cut::Cut;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rule {
    Moves,
    Keeps,
    Blend(f64),
    Height(f64),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reads {
    pub moves: f64,
    pub keeps: f64,
    pub lean: f64,
}

impl Reads {
    pub fn sigma(&self, rule: Rule) -> f64 {
        match rule {
            Rule::Moves => self.moves,
            Rule::Keeps => self.keeps,
            Rule::Blend(dial) => self.moves + dial * (self.keeps - self.moves),
            Rule::Height(dial) => self.moves + dial * self.lean,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Ahead<'a> {
    cut: &'a Cut,
    to: Moment,
    forward: f64,
}

impl<'a> Ahead<'a> {
    pub fn new(cut: &'a Cut, to: Moment) -> Self {
        Self::at_forward(cut, to, cut.forward * to.index / cut.moment.index)
    }

    pub fn at_forward(cut: &'a Cut, to: Moment, forward: f64) -> Self {
        Self { cut, to, forward }
    }

    pub fn strike_at(&self, x: f64) -> f64 {
        let rest = self.forward * (x * self.to.tau.sqrt()).exp();
        self.to.settling.forward(rest)
    }

    pub fn movement(&self) -> f64 {
        (self.forward / self.cut.forward).ln()
    }

    pub fn usual_days(&self) -> f64 {
        self.movement().abs() / self.cut.height
    }

    pub fn is_settled(&self) -> bool {
        self.to.tau <= 0.0
    }

    pub fn reads(&self, strike: f64) -> Option<Reads> {
        let height = self.cut.height;
        if self.is_settled() {
            return Some(Reads {
                moves: height,
                keeps: height,
                lean: 0.0,
            });
        }
        Some(Reads {
            moves: self.cut.at(self.to.place(strike, self.forward)?)?,
            keeps: self.cut.at(self.cut.place(strike)?)?,
            lean: self.cut.tilt * self.movement() / self.cut.moment.tau.sqrt(),
        })
    }

    pub fn price(&self, side: Side, strike: f64, sigma: f64) -> Option<f64> {
        let Moment {
            tau, years, rate, ..
        } = self.to;
        let discount = (-rate * years).exp();
        let worth = |forward: f64, strike: f64| match side {
            Side::Call => (forward - strike).max(0.0) * discount,
            Side::Put => (strike - forward).max(0.0) * discount,
        };
        let settling = self.to.settling;
        if let Settling::Part { left, mean } = settling
            && left <= 0.0
        {
            return Some(worth(mean, strike));
        }
        let (rest, share) = (settling.strike(strike), settling.share());
        if rest <= 0.0 || self.is_settled() || sigma <= 0.0 {
            return Some(share * worth(self.forward, rest));
        }
        let yearly = sigma * (tau / years).sqrt();
        let values = black76(side, self.forward, rest, years, rate, yearly).ok()?;
        Some(share * values.price)
    }
}

pub fn predict(cut: &Cut, rule: Rule, to: Moment, side: Side, strike: f64) -> Option<f64> {
    let ahead = Ahead::new(cut, to);
    let sigma = ahead.reads(strike)?.sigma(rule);
    (sigma > 0.0).then(|| ahead.price(side, strike, sigma))?
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/rules.rs"]
pub(crate) mod tests;
