use crate::archive::chain::columns::Side;
use crate::greeks::lanes::{WIDE, each};
use crate::greeks::premium::Premium;
use crate::whatif::average::{Moment, Settling};
use crate::whatif::cut::Cut;
use crate::whatif::form::Shape;
use crate::whatif::growth::{Growth, gone};
use crate::whatif::told::Told;

const STEPS: usize = 10;
pub const TIMES: [f64; STEPS + 1] = [0.0, 0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9, 1.0];
pub const SLOPE: f64 = 0.05;
const SOME_VOLATILITY: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Alone {
    pub time: f64,
    pub drift: f64,
    pub bend: Option<Growth>,
}

impl Alone {
    pub const NOTHING: Self = Self {
        time: 0.0,
        drift: 0.0,
        bend: None,
    };

    pub fn grown(self, passed: f64) -> f64 {
        (self.drift * passed).exp()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dials {
    pub alone: Alone,
    pub answer: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Rule {
    Moves,
    Keeps,
    Blend(Dials),
    Height(Dials),
    Slope(Dials),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reads {
    keeps: f64,
    moved: [f64; STEPS + 1],
    stood: Option<[f64; STEPS + 1]>,
    places: (f64, f64),
    height: f64,
    gone_by: (f64, f64),
    tilt: f64,
    gone: f64,
    passed: f64,
}

impl Rule {
    pub fn stepped(self, drift: f64, answer: f64) -> Self {
        let step = |dials: Dials| Dials {
            alone: Alone {
                drift: dials.alone.drift + drift,
                ..dials.alone
            },
            answer: dials.answer + answer,
        };
        match self {
            Self::Moves | Self::Keeps => self,
            Self::Blend(dials) => Self::Blend(step(dials)),
            Self::Height(dials) => Self::Height(step(dials)),
            Self::Slope(dials) => Self::Slope(step(dials)),
        }
    }
}

impl Reads {
    pub fn sigma(&self, rule: Rule) -> Option<f64> {
        let (shape, dials) = match rule {
            Rule::Moves => return Some(self.moved[0]),
            Rule::Keeps => return Some(self.keeps),
            Rule::Blend(dials) => (Shape::Blend, dials),
            Rule::Height(dials) => (Shape::Height, dials),
            Rule::Slope(dials) => (Shape::Slope, dials),
        };
        Some(self.told(shape, dials.alone)?.at(dials.answer))
    }

    pub fn told(&self, shape: Shape, alone: Alone) -> Option<Told> {
        let (moved, stood) = self.places;
        let level = self.read(&self.moved, moved, alone)?;
        let (by, along) = match shape {
            Shape::Blend => (self.read(self.stood.as_ref()?, stood, alone)? - level, 1.0),
            Shape::Height => (self.tilt, self.gone),
            Shape::Slope => (-SLOPE, self.gone),
        };
        Some(Told {
            level,
            by,
            along,
            grown: alone.grown(self.passed),
        })
    }

    fn read(&self, sigmas: &[f64; STEPS + 1], place: f64, alone: Alone) -> Option<f64> {
        match alone.bend {
            None => Some(at_time(sigmas, alone.time)),
            Some(growth) => Some(sigmas[0] + growth.gained(self.height, self.gone_by, place)),
        }
    }

    pub fn are_for_every_rule(&self) -> bool {
        self.stood.is_some()
    }
}

fn blended(moved: f64, stood: f64, dials: Dials) -> f64 {
    moved + dials.answer * (stood - moved)
}

fn at_time(sigmas: &[f64; STEPS + 1], time: f64) -> f64 {
    let step = time.clamp(0.0, 1.0) * STEPS as f64;
    let low = (step as usize).min(STEPS - 1);
    let share = step - low as f64;
    sigmas[low] + share * (sigmas[low + 1] - sigmas[low])
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Stretches([f64; STEPS + 1]);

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

    pub fn beyond_the_index(&self) -> f64 {
        self.forward - self.cut.forward * self.to.index / self.cut.moment.index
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

    pub fn stretches(&self) -> Stretches {
        Stretches(TIMES.map(|time| self.stretch(time)))
    }

    pub fn reads(&self, strike: f64) -> Option<Reads> {
        self.reads_by(strike, &self.stretches())
    }

    pub fn reads_by(&self, strike: f64, stretches: &Stretches) -> Option<Reads> {
        let height = self.cut.height;
        let mut reads = Reads {
            keeps: height,
            moved: [height; STEPS + 1],
            stood: Some([height; STEPS + 1]),
            places: (0.0, 0.0),
            height,
            gone_by: (0.0, 0.0),
            tilt: self.cut.tilt,
            gone: 0.0,
            passed: 0.0,
        };
        if !self.is_settled() {
            let (moved, stood) = self.places(strike)?;
            reads.keeps = self.cut.at(self.cut.place(strike)?)?;
            reads.places = (moved, stood);
            reads.gone = self.gone();
            reads.passed = self.passed();
            reads.gone_by = self.gone_by();
            let along = |place: f64| {
                let mut sigmas = [height; STEPS + 1];
                for (sigma, stretch) in sigmas.iter_mut().zip(stretches.0) {
                    *sigma = self.cut.at(place * stretch)?;
                }
                Some(sigmas)
            };
            reads.moved = along(moved)?;
            reads.stood = along(stood);
        }
        Some(reads)
    }

    fn gone_by(&self) -> (f64, f64) {
        (gone(self.cut.moment.tau), gone(self.to.tau))
    }

    pub fn sigma(&self, strike: f64, rule: Rule) -> Option<f64> {
        if self.is_settled() {
            return Some(self.cut.height);
        }
        let (moved, stood) = self.places(strike)?;
        let at = |place: f64, dials: Dials| match dials.alone.bend {
            None => self.cut.at(place * self.stretch(dials.alone.time)),
            Some(growth) => {
                let gained = growth.gained(self.cut.height, self.gone_by(), place);
                Some(self.cut.at(place)? + gained)
            }
        };
        let (sigma, dials) = match rule {
            Rule::Moves => return self.cut.at(moved),
            Rule::Keeps => return self.cut.at(self.cut.place(strike)?),
            Rule::Blend(dials) => (blended(at(moved, dials)?, at(stood, dials)?, dials), dials),
            Rule::Height(dials) => {
                let lift = dials.answer * self.cut.tilt * self.gone();
                (at(moved, dials)? + lift, dials)
            }
            Rule::Slope(dials) => {
                let lift = dials.answer * SLOPE * self.gone();
                (at(moved, dials)? - lift, dials)
            }
        };
        Some(sigma * dials.alone.grown(self.passed()))
    }

    fn places(&self, strike: f64) -> Option<(f64, f64)> {
        let stands = self.cut.forward;
        let share = self.to.settling.share();
        let rest = stands + (strike - self.cut.settles_at()) / share;
        let stood = (rest > 0.0).then(|| (rest / stands).ln() / self.to.tau.sqrt())?;
        Some((self.to.place(strike, self.forward)?, stood))
    }

    fn stretch(&self, time: f64) -> f64 {
        let reach = |moment: &Moment| moment.settling.share() * moment.tau.sqrt();
        (reach(&self.to) / reach(&self.cut.moment)).powf(time)
    }

    pub fn height(&self) -> f64 {
        self.cut.height
    }

    pub fn passed(&self) -> f64 {
        self.cut.moment.tau - self.to.tau
    }

    fn gone(&self) -> f64 {
        self.movement() / self.cut.moment.tau.sqrt()
    }

    pub fn premiums(&self, side: Side, strike: f64) -> Premiums {
        Premiums::of(&self.to, self.forward, side, strike)
    }

    pub fn price(&self, side: Side, strike: f64, sigma: f64) -> Option<f64> {
        self.premiums(side, strike).at(sigma)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Premiums {
    Exercised(f64),
    Alive {
        exercised: f64,
        share: f64,
        yearly: f64,
        premium: Premium,
    },
}

impl Premiums {
    pub fn of(to: &Moment, forward: f64, side: Side, strike: f64) -> Self {
        let Moment {
            tau,
            years,
            rate,
            settling,
            ..
        } = *to;
        let discount = (-rate * years).exp();
        let worth = |forward: f64, strike: f64| match side {
            Side::Call => (forward - strike).max(0.0) * discount,
            Side::Put => (strike - forward).max(0.0) * discount,
        };
        if let Settling::Part { left, mean } = settling
            && left <= 0.0
        {
            return Self::Exercised(worth(mean, strike));
        }
        let (rest, share) = (settling.strike(strike), settling.share());
        let exercised = share * worth(forward, rest);
        if rest <= 0.0 || tau <= 0.0 {
            return Self::Exercised(exercised);
        }
        Self::Alive {
            exercised,
            share,
            yearly: (tau / years).sqrt(),
            premium: Premium::new(side, forward, rest, years, rate),
        }
    }

    pub fn at(&self, sigma: f64) -> Option<f64> {
        match self {
            Self::Exercised(worth) => Some(*worth),
            Self::Alive { exercised, .. } if sigma <= 0.0 => Some(*exercised),
            Self::Alive {
                share,
                yearly,
                premium,
                ..
            } => Some(share * premium.at(sigma * yearly)?),
        }
    }

    pub fn at_each(&self, sigmas: &[f64]) -> Vec<f64> {
        let Self::Alive {
            exercised,
            share,
            yearly,
            premium,
        } = self
        else {
            let price = |sigma: &f64| self.at(*sigma).filter(|_| !sigma.is_nan());
            return sigmas
                .iter()
                .map(|sigma| price(sigma).unwrap_or(f64::NAN))
                .collect();
        };
        let mut found = Vec::with_capacity(sigmas.len());
        for some in sigmas.chunks(WIDE) {
            let asked = each(|lane| match some.get(lane) {
                Some(sigma) if *sigma > 0.0 => sigma * yearly,
                _ => SOME_VOLATILITY,
            });
            let priced = premium.at_each(&asked);
            found.extend(some.iter().zip(priced).map(|(sigma, price)| match *sigma {
                sigma if sigma <= 0.0 => *exercised,
                sigma if sigma.is_finite() => share * price,
                _ => f64::NAN,
            }));
        }
        found
    }
}

pub fn predict(cut: &Cut, rule: Rule, to: Moment, side: Side, strike: f64) -> Option<f64> {
    let ahead = Ahead::new(cut, to);
    let sigma = ahead.sigma(strike, rule)?;
    (sigma > 0.0).then(|| ahead.price(side, strike, sigma))?
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/rules.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/rules_bent.rs"]
mod bent_tests;
