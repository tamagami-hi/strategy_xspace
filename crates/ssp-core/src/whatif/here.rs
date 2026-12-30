use crate::archive::chain::columns::Side;
use crate::whatif::average::{Moment, Settling};
use crate::whatif::between::rule_after;
use crate::whatif::cut::Cut;
use crate::whatif::forces::{Stand, shares};
use crate::whatif::form::Way;
use crate::whatif::judge::JUDGED_WITHIN;
use crate::whatif::peak::Untold;
use crate::whatif::price::{Contract, LONGEST};
use crate::whatif::rules::{Ahead, Rule};
use crate::whatif::spot::MINUTE;
use crate::whatif::steps::{MEASURED_AHEAD, Steps};

const AT_ONCE: f64 = 1.0;
const A_HAIR: f64 = 1e-9;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum When {
    At { second: u64, minutes: f64 },
    Settled,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Volatility {
    ByTheRule { times: f64 },
    Own { yearly: f64 },
}

impl Volatility {
    pub const AS_IT_GOES: Self = Self::ByTheRule { times: 1.0 };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Parts {
    pub index: f64,
    pub time: f64,
    pub volatility: f64,
}

pub struct Here<'a> {
    pub(super) cut: Cut,
    pub(super) second: u64,
    pub(super) steps: Steps<'a>,
}

pub fn pays(legs: &[Contract], settles_at: f64) -> f64 {
    let each = legs.iter().map(|leg| match leg.side {
        Side::Call => (settles_at - leg.strike).max(0.0),
        Side::Put => (leg.strike - settles_at).max(0.0),
    });
    each.sum()
}

impl<'a> Here<'a> {
    pub fn now(steps: Steps<'a>) -> Self {
        Self {
            cut: steps.known.cut().level_beyond(),
            second: steps.known.second(),
            steps,
        }
    }

    pub fn index(&self) -> f64 {
        self.cut.moment.index
    }

    pub fn second(&self) -> u64 {
        self.second
    }

    pub(super) fn moment(&self, index: f64, second: u64) -> Moment {
        match second == self.second {
            true => Moment {
                index,
                ..self.cut.moment
            },
            false => self.steps.behind.standing_at(&self.cut, index, second),
        }
    }

    pub(super) fn rule(&self, minutes: f64, to: Moment) -> Option<Rule> {
        let known = self.steps.known;
        let minute = (self.second - known.hours().open) / MINUTE;
        let way = Way::of(0.0, to.index - self.index());
        let place = (self.steps.behind.group(minute as usize), way);
        let moved = Ahead::new(&self.cut, to).usual_days();
        let minutes = minutes.clamp(AT_ONCE, LONGEST);
        rule_after(
            minutes,
            self.steps.dialled,
            place,
            (known.evening().vix, moved),
        )
    }

    fn sigma(
        &self,
        strike: f64,
        (to, minutes): (Moment, f64),
        volatility: Volatility,
    ) -> Result<f64, Untold> {
        let ahead = Ahead::new(&self.cut, to);
        let sigma = match volatility {
            Volatility::ByTheRule { times } => {
                let rule = self.rule(minutes, to).ok_or(Untold::NoRule)?;
                ahead.sigma(strike, rule).map(|sigma| times * sigma)
            }
            Volatility::Own { yearly } => {
                let still = Moment {
                    index: self.index(),
                    ..to
                };
                let still = Ahead::new(&self.cut, still).sigma(strike, Rule::Moves);
                let there = ahead.sigma(strike, Rule::Moves);
                let its = yearly * (to.years / to.tau).sqrt();
                there.zip(still).map(|(there, still)| its * there / still)
            }
        };
        sigma
            .filter(|sigma| *sigma > 0.0)
            .ok_or(Untold::NoVolatilityFits)
    }

    pub(super) fn reaches(
        &self,
        index: f64,
        second: u64,
        volatility: Volatility,
    ) -> Result<(), Untold> {
        if matches!(volatility, Volatility::Own { .. }) {
            return Ok(());
        }
        if (index / self.index() - 1.0).abs() > JUDGED_WITHIN + A_HAIR {
            return Err(Untold::OutOfReach);
        }
        match second > self.second + MEASURED_AHEAD * MINUTE {
            true => Err(Untold::NotMeasuredSoFar),
            false => Ok(()),
        }
    }

    pub fn worth(
        &self,
        legs: &[Contract],
        (index, when): (f64, When),
        volatility: Volatility,
    ) -> Result<f64, Untold> {
        let When::At { second, minutes } = when else {
            return Ok(pays(legs, index));
        };
        self.reaches(index, second, volatility)?;
        let to = self.moment(index, second);
        let ahead = Ahead::new(&self.cut, to);
        let mut worth = 0.0;
        for leg in legs {
            let sigma = self.sigma(leg.strike, (to, minutes), volatility)?;
            let price = ahead.price(leg.side, leg.strike, sigma);
            worth += price.ok_or(Untold::NoPrice)?;
        }
        Ok(worth)
    }

    pub fn worth_now(&self, legs: &[Contract]) -> Result<f64, Untold> {
        let ahead = Ahead::new(&self.cut, self.cut.moment);
        let price = |leg: &Contract| {
            let sigma = ahead.sigma(leg.strike, Rule::Keeps)?;
            ahead.price(leg.side, leg.strike, sigma)
        };
        let worth = legs.iter().map(price).sum::<Option<f64>>();
        worth.ok_or(Untold::NoPrice)
    }

    pub fn yearly(&self, strike: f64, when: When, volatility: Volatility) -> Option<f64> {
        let When::At { second, minutes } = when else {
            return None;
        };
        let to = self.moment(self.index(), second);
        let sigma = self.sigma(strike, (to, minutes), volatility).ok()?;
        (to.tau > 0.0).then(|| sigma * (to.tau / to.years).sqrt())
    }

    pub fn yearly_now(&self, strike: f64) -> Option<f64> {
        let Moment { tau, years, .. } = self.cut.moment;
        let sigma = self.cut.at(self.cut.place(strike)?)?;
        Some(sigma * (tau / years).sqrt())
    }

    pub fn parts(
        &self,
        legs: &[Contract],
        (index, when): (f64, When),
        volatility: Volatility,
    ) -> Result<Parts, Untold> {
        let mut parts = Parts {
            index: 0.0,
            time: 0.0,
            volatility: 0.0,
        };
        for leg in legs {
            let beside = self.cut.place(leg.strike).and_then(|at| self.cut.at(at));
            let beside = beside.ok_or(Untold::NoPrice)? - self.cut.height;
            let from = Stand {
                moment: self.cut.moment,
                gap: self.cut.forward / self.index(),
                height: self.cut.height,
                beside,
            };
            let to = match when {
                When::At { second, minutes } => {
                    let to = self.moment(index, second);
                    let sigma = self.sigma(leg.strike, (to, minutes), volatility)?;
                    Stand {
                        moment: to,
                        height: sigma - beside,
                        ..from
                    }
                }
                When::Settled => Stand {
                    moment: Moment {
                        tau: 0.0,
                        years: 0.0,
                        index,
                        settling: Settling::Part {
                            left: 0.0,
                            mean: index,
                        },
                        ..from.moment
                    },
                    ..from
                },
            };
            let came = shares(*leg, &from, &to).ok_or(Untold::NoPrice)?;
            parts.index += came.index;
            parts.time += came.time;
            parts.volatility += came.volatility;
        }
        Ok(parts)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/here.rs"]
pub(crate) mod tests;
