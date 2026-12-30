use crate::whatif::average::Settling;
use crate::whatif::cut::{Cut, Point};
use crate::whatif::here::{Here, Volatility};
use crate::whatif::peak::Untold;
use crate::whatif::price::Contract;
use crate::whatif::rules::Ahead;
use crate::whatif::spot::MINUTE;

const HALVINGS: usize = 60;
const NONE: f64 = 0.0;
const MOST: f64 = 50.0;
const A_TICK: f64 = 0.05;
pub const A_QUARTER: f64 = 15.0;

impl Cut {
    fn times(&self, times: f64) -> Option<Self> {
        let point = |point: &Point| Point {
            sigma: point.sigma * times,
            ..*point
        };
        let points = self.read().map(point).collect();
        let cut = Self::through(points, self.moment, (self.forward, self.forward_gap))?;
        Some(cut.level_beyond())
    }
}

impl<'a> Here<'a> {
    fn on(&self, cut: Cut, second: u64) -> Self {
        Self {
            cut,
            second,
            steps: self.steps,
        }
    }

    pub fn costing(&self, legs: &[Contract], price: f64) -> Result<Self, Untold> {
        let with = |times: f64| -> Result<Self, Untold> {
            let cut = self.cut.times(times).ok_or(Untold::NoSmile)?;
            Ok(self.on(cut, self.second))
        };
        let costs = |times: f64| with(times)?.worth_now(legs);
        if price < costs(NONE)? + A_TICK {
            return Err(Untold::LessThanItPays);
        }
        if price > costs(MOST)? {
            return Err(Untold::NoVolatilityFits);
        }
        let (mut low, mut high) = (NONE, MOST);
        for _ in 0..HALVINGS {
            let half = (low + high) / 2.0;
            match costs(half)? < price {
                true => low = half,
                false => high = half,
            }
        }
        with(high)
    }

    pub fn standing_on(
        &self,
        (index, second): (f64, u64),
        has_a_price: bool,
    ) -> Result<Self, Untold> {
        if (index, second) == (self.index(), self.second) {
            return Ok(self.on(self.cut.clone(), second));
        }
        let is_settling = self.cut.moment.settling != Settling::Whole;
        if is_settling && second != self.second {
            return Err(Untold::PartOfTheSettlementIsKnown);
        }
        let cut = match has_a_price {
            true => Cut {
                moment: self.moment(index, second),
                forward: self.cut.forward * index / self.index(),
                ..self.cut.clone()
            },
            false => self.carried(index, second)?,
        };
        Ok(self.on(cut, second))
    }

    fn carried(&self, index: f64, second: u64) -> Result<Cut, Untold> {
        let passed = second.checked_sub(self.second);
        let passed = passed.ok_or(Untold::NotMeasuredSoFar)? / MINUTE;
        self.reaches(index, second, Volatility::AS_IT_GOES)?;
        let to = self.moment(index, second);
        let rule = self.rule((passed as f64).max(A_QUARTER), to);
        let rule = rule.ok_or(Untold::NoRule)?;
        let here = Ahead::new(&self.cut, self.cut.moment);
        let ahead = Ahead::new(&self.cut, to);
        let forward = self.cut.forward * index / self.index();
        let carried = self.cut.read().map(|point| {
            let strike = here.strike_at(point.x);
            Some(Point {
                x: to.place(strike, forward)?,
                sigma: ahead.sigma(strike, rule)?,
            })
        });
        let points = carried.collect::<Option<Vec<Point>>>();
        let points = points.ok_or(Untold::NoSmile)?;
        let cut = Cut::through(points, to, (forward, self.cut.forward_gap));
        Ok(cut.ok_or(Untold::NoSmile)?.level_beyond())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/typed.rs"]
mod tests;
