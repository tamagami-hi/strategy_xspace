use super::lanes::{Asked, Lanes, WIDE, each, prices};
use super::{normal, theta_of};
use crate::archive::chain::columns::Side;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Premium {
    sign: f64,
    forward: f64,
    strike: f64,
    away: f64,
    root: f64,
    discount: f64,
}

impl Premium {
    pub fn new(side: Side, forward: f64, strike: f64, years: f64, rate: f64) -> Self {
        Self {
            sign: theta_of(side),
            forward,
            strike,
            away: (forward / strike).ln(),
            root: years.sqrt(),
            discount: (-rate * years).exp(),
        }
    }

    pub fn at(&self, sigma: f64) -> Option<f64> {
        let spread = sigma * self.root;
        if !(spread.is_finite() && spread > 0.0) {
            return None;
        }
        let d1 = (self.away + spread * spread / 2.0) / spread;
        let d2 = d1 - spread;
        let (near, far) = (normal(self.sign * d1), normal(self.sign * d2));
        let worth = self.forward * near - self.strike * far;
        let price = (self.sign * self.discount * worth).max(0.0);
        price.is_finite().then_some(price)
    }

    pub fn at_each(&self, sigmas: &Lanes) -> Lanes {
        let [found] = prices(
            [self.sign],
            &Asked {
                discount: self.discount,
                forward: &[self.forward; WIDE],
                strike: &[self.strike; WIDE],
                away: &[self.away; WIDE],
                spread: &each(|lane| sigmas[lane] * self.root),
            },
        );
        found
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/greeks/premium.rs"]
mod tests;
