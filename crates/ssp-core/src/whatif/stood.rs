use crate::greeks::{Values, black76};
use crate::whatif::average::Moment;
use crate::whatif::price::{Contract, Pricer};

const A_POINT: f64 = 0.01;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stood {
    of: Contract,
    moment: Moment,
    carried: f64,
    pub spot: f64,
    pub yearly: f64,
}

impl Stood {
    pub fn on_a_line(
        pricer: &Pricer<'_>,
        of: Contract,
        (path, minute): (usize, usize),
    ) -> Option<Self> {
        let moment = pricer.moment(path, minute)?;
        let sigma = pricer.sigma(of.strike, path, minute)?;
        let yearly = sigma * (moment.tau / moment.years).sqrt();
        yearly.is_finite().then(|| Self {
            of,
            moment,
            carried: pricer.carried(path, minute),
            spot: moment.index,
            yearly,
        })
    }

    fn values(&self, index: f64, yearly: f64) -> Option<Values> {
        let Moment {
            years,
            rate,
            settling,
            ..
        } = self.moment;
        let (share, rest) = (settling.share(), settling.strike(self.of.strike));
        let forward = index * self.carried;
        let one = black76(self.of.side, forward, rest, years, rate, yearly).ok()?;
        Some(Values {
            price: share * one.price,
            delta: share * one.delta,
            gamma: share * one.gamma,
            theta: share * one.theta,
            vega: share * one.vega,
            rho: share * one.rho,
        })
    }

    pub fn greeks(&self) -> Option<Values> {
        self.values(self.spot, self.yearly)
    }

    pub fn by_a_point(&self) -> Option<f64> {
        let more = self.values(self.spot, self.yearly + A_POINT)?;
        Some(more.price - self.greeks()?.price)
    }

    pub fn moved(&self, by: f64) -> Option<f64> {
        let there = self.values(self.spot + by, self.yearly)?;
        Some(there.price - self.greeks()?.price)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/stood.rs"]
mod tests;
