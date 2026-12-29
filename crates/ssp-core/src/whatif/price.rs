use crate::archive::chain::columns::Side;
use crate::greeks::lanes::{Asked, Lanes, WIDE, each, prices};
use crate::whatif::average::{Moment, Settling};
use crate::whatif::behind::Behind;
use crate::whatif::between::rule_after;
use crate::whatif::cloud::Columns;
use crate::whatif::cut::{Cut, Point};
use crate::whatif::errors::Dialled;
use crate::whatif::fades::{BEND, Small, TILT};
use crate::whatif::form::Way;
use crate::whatif::growth::{Gained, Growth, gone};
use crate::whatif::known::{Known, NotKnown};
use crate::whatif::paths::Paths;
use crate::whatif::rules::{Alone, Dials, Rule};
use crate::whatif::spot::MINUTE;
use crate::whatif::still::Still;
use means::means;
pub use rolling::{in_paise, nearest_listed};
pub use stands::PathAt;

mod beyond;
mod means;
mod rolling;
mod stands;

pub const LONGEST: f64 = 120.0;
const TILT_REACHES: f64 = 2.0;
const TICKS_A_RUPEE: f64 = 20.0;
const TICK_PAISE: i64 = 5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Contract {
    pub side: Side,
    pub strike: f64,
}

pub fn shown_paise(price: f64) -> i64 {
    let ticks = (price * TICKS_A_RUPEE).round() as i64;
    ticks.max(1) * TICK_PAISE
}

#[derive(Debug, Clone, PartialEq)]
pub struct Priced {
    pub count: usize,
    pub values: Vec<f32>,
    pub beyond: bool,
    pub unpriced: usize,
}

impl Priced {
    pub fn columns(&self) -> Columns<'_> {
        Columns::of(self.count, &self.values)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Bent {
    gained: Gained,
    at_the_money: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Minute {
    left: f64,
    root: f64,
    years: f64,
    discount: f64,
    settling: Option<(f64, usize)>,
    stretch: f64,
    bent: Option<Bent>,
}

impl Minute {
    fn settling(&self, stand: &PathAt) -> Settling {
        match self.settling {
            None => Settling::Whole,
            Some((left, _)) => Settling::Part {
                left,
                mean: stand.mean,
            },
        }
    }
}

#[derive(Debug)]
pub struct Pricer<'a> {
    paths: &'a Paths,
    cut: &'a Cut,
    bend: Option<Growth>,
    second: u64,
    carried: f64,
    minutes: Vec<Minute>,
    means: Vec<f32>,
}

pub(super) fn alone(rule: Option<Rule>) -> Option<Alone> {
    match rule? {
        Rule::Moves | Rule::Keeps => None,
        Rule::Blend(dials) | Rule::Height(dials) | Rule::Slope(dials) => {
            let Dials { alone, .. } = dials;
            Some(alone)
        }
    }
}

impl<'a> Pricer<'a> {
    pub fn new(
        known: &'a Known,
        behind: &Behind,
        paths: &'a Paths,
        dialled: &dyn Dialled,
    ) -> Result<Self, NotKnown> {
        let cut = known.cut();
        let (from, second) = (paths.from, known.second());
        let place = |way| (behind.group(from), way);
        let vix = known.evening().vix;
        let told = |minutes: f64| {
            let of = |way| alone(rule_after(minutes, dialled, place(way), (vix, 0.0)));
            let [fall, rise] = Way::ALL.map(of);
            Some((fall?, rise?))
        };
        let (fall, _) = told(LONGEST).ok_or(NotKnown::NoRule)?;
        let reach = |share: f64, left: f64| share * left.sqrt();
        let then = reach(cut.moment.settling.share(), behind.left(from));
        let bent = |left: f64| {
            let by = (gone(cut.moment.tau), gone(left));
            let gained = fall.bend?.between(cut.height, by);
            let at_the_money = gained.at(0.0);
            Some(Bent {
                gained,
                at_the_money,
            })
        };
        let window = behind.averaged();
        let mut minutes = Vec::with_capacity(paths.minutes());
        for at in 0..paths.minutes() {
            let ends = second + at as u64 * MINUTE;
            let left = behind.left(from + at);
            let (one, other) = told((at as f64).clamp(1.0, LONGEST)).ok_or(NotKnown::NoRule)?;
            let time = (one.time + other.time) / 2.0;
            let settling = window
                .filter(|(opens, _)| ends > *opens)
                .map(|(opens, to)| {
                    let share = to.saturating_sub(ends) as f64 / (to - opens) as f64;
                    (share, ((ends - opens) / MINUTE) as usize)
                });
            let years = behind.years(ends);
            minutes.push(Minute {
                left,
                root: left.sqrt(),
                years,
                discount: (-cut.moment.rate * years).exp(),
                settling,
                stretch: (reach(settling.map_or(1.0, |(share, _)| share), left) / then).powf(time),
                bent: bent(left),
            });
        }
        let means = means(known, paths, &minutes)?;
        Ok(Self {
            paths,
            cut,
            bend: fall.bend,
            second,
            carried: cut.forward / cut.moment.index,
            minutes,
            means,
        })
    }

    fn wings(&self, minute: &Minute, x: f64) -> f64 {
        let Some((first, last)) = self.cut.points.first().zip(self.cut.points.last()) else {
            return f64::NAN;
        };
        let held = |x: f64| x.clamp(first.x, last.x);
        let height = self.cut.height;
        let read = |x: f64| self.cut.at(held(x)).unwrap_or(f64::NAN);
        match &minute.bent {
            None => read(x * minute.stretch) - height,
            Some(Bent {
                gained,
                at_the_money,
            }) => read(x) - height + gained.at(held(x)) - at_the_money,
        }
    }

    fn slight(&self, x: f64, height: f64, small: Small) -> f64 {
        let ends = self.cut.points.first().zip(self.cut.points.last());
        let held = ends.map_or(x, |(first, last)| x.clamp(first.x, last.x));
        let place = held / height;
        let tilt = small[TILT] * place.clamp(-TILT_REACHES, TILT_REACHES);
        height * (tilt + small[BEND] * place.powi(2).min(1.0))
    }

    pub fn contract(&self, contract: Contract) -> Priced {
        self.sum_of([contract.side], contract.strike)
    }

    pub fn straddle(&self, strike: f64) -> Priced {
        self.sum_of([Side::Call, Side::Put], strike)
    }

    fn sum_of<const SIDES: usize>(&self, sides: [Side; SIDES], strike: f64) -> Priced {
        let values = self.each_sum(sides, |_, _| strike);
        Priced {
            count: self.paths.count,
            unpriced: self.paths.without(&values),
            values,
            beyond: self.is_beyond(strike),
        }
    }

    fn each_sum<const SIDES: usize>(
        &self,
        sides: [Side; SIDES],
        mut strike: impl FnMut(usize, &PathAt) -> f64,
    ) -> Vec<f32> {
        let count = self.paths.count;
        let mut values = vec![f32::NAN; count * self.minutes.len()];
        self.each_eight(|(at, paths), stands| {
            let last = paths.end - 1;
            let path = |lane: usize| (paths.start + lane).min(last);
            let strikes = std::array::from_fn(|lane| strike(path(lane), &stands[lane]));
            let found = self.eight((sides, &strikes), at, stands);
            for (lane, value) in values[at * count..][paths].iter_mut().enumerate() {
                *value = found.iter().map(|found| found[lane] as f32).sum();
            }
        });
        values
    }

    pub fn each(&self, contract: Contract, minute: usize, stands: &[PathAt]) -> Vec<f64> {
        let eight = |some: &[PathAt]| {
            let stands = std::array::from_fn(|lane| some[lane.min(some.len() - 1)]);
            let [found] = self.eight(([contract.side], &[contract.strike; WIDE]), minute, &stands);
            found.into_iter().take(some.len()).collect::<Vec<f64>>()
        };
        stands.chunks(WIDE).flat_map(eight).collect()
    }

    pub fn moment(&self, path: usize, minute: usize) -> Option<Moment> {
        let (stand, at) = (self.path_at(path, minute), &self.minutes[minute]);
        (!stand.spot.is_nan()).then(|| Moment {
            tau: at.left,
            years: at.years,
            rate: self.cut.moment.rate,
            index: stand.spot,
            settling: at.settling(&stand),
        })
    }

    pub fn carried(&self, path: usize, minute: usize) -> f64 {
        self.carried * self.path_at(path, minute).widened()
    }

    fn forward(&self, stand: &PathAt) -> f64 {
        stand.spot * self.carried * stand.widened()
    }

    fn volatility(&self, minute: &Minute, x: f64, stand: &PathAt) -> f64 {
        let wings = self.wings(minute, x) * stand.grown;
        stand.times * (stand.height + wings + self.slight(x, stand.height, stand.small))
    }

    pub fn sigma(&self, strike: f64, path: usize, minute: usize) -> Option<f64> {
        let moment = self.moment(path, minute).filter(|now| now.tau > 0.0)?;
        let stand = self.path_at(path, minute);
        let place = moment.place(strike, self.forward(&stand))?;
        Some(self.volatility(&self.minutes[minute], place, &stand))
    }

    pub fn at_place(&self, x: f64, stand: &PathAt, minute: usize) -> f64 {
        self.volatility(&self.minutes[minute], x, stand)
    }

    pub fn takes(
        &self,
        behind: &Behind,
        (of, second): (Contract, u64),
        (path, minute): (usize, usize),
    ) -> Option<f64> {
        let cut = self.smile(path, minute)?;
        let now = self.second + minute as u64 * MINUTE;
        let within = second > now && second <= behind.settles();
        let standing = within.then(|| behind.standing(&cut, second))?;
        Still::with_a_bend(&cut, self.bend).takes(standing, of.side, of.strike)
    }

    fn smile(&self, path: usize, minute: usize) -> Option<Cut> {
        let moment = self.moment(path, minute).filter(|now| now.tau > 0.0)?;
        let (stand, at) = (self.path_at(path, minute), &self.minutes[minute]);
        let points = self.cut.points.iter().map(|point| {
            let x = match self.bend {
                None => point.x / at.stretch,
                Some(_) => point.x,
            };
            Point {
                x,
                sigma: self.volatility(at, x, &stand),
            }
        });
        let cut = Cut {
            moment,
            forward: self.forward(&stand),
            points: points.collect(),
            height: stand.height,
            ..self.cut.clone()
        };
        Some(cut.level_beyond())
    }

    fn eight<const SIDES: usize>(
        &self,
        (sides, strikes): ([Side; SIDES], &Lanes),
        at: usize,
        stands: &[PathAt; WIDE],
    ) -> [Lanes; SIDES] {
        let minute = &self.minutes[at];
        let Minute { discount, root, .. } = *minute;
        let signs = sides.map(|side| match side {
            Side::Call => 1.0,
            Side::Put => -1.0,
        });
        let forward = each(|lane| self.forward(&stands[lane]));
        let settling = |lane: usize| minute.settling(&stands[lane]);
        let rest = each(|lane| settling(lane).strike(strikes[lane]));
        let away = each(|lane| (forward[lane] / rest[lane]).ln());
        let sigma = each(|lane| self.volatility(minute, -away[lane] / root, &stands[lane]));
        let is_open =
            |lane: usize| minute.left > 0.0 && rest[lane] > 0.0 && settling(lane).share() > 0.0;
        let asked = |lane: usize| is_open(lane) && sigma[lane] > 0.0;
        let safe = |of: &Lanes| each(|lane| if asked(lane) { of[lane] } else { 1.0 });
        let asked_of = Asked {
            discount,
            forward: &forward,
            strike: &rest,
            away: &safe(&away),
            spread: &safe(&each(|lane| sigma[lane] * root)),
        };
        let mut found = prices(signs, &asked_of);
        for (found, sign) in found.iter_mut().zip(signs) {
            let worth = |by: f64| (sign * by).max(0.0) * discount;
            *found = each(|lane| match settling(lane) {
                _ if stands[lane].spot.is_nan() || strikes[lane].is_nan() => f64::NAN,
                Settling::Part { left, mean } if left <= 0.0 => worth(mean - strikes[lane]),
                part if !is_open(lane) => part.share() * worth(forward[lane] - rest[lane]),
                part if asked(lane) => part.share() * found[lane],
                _ => f64::NAN,
            });
        }
        found
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/price.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/price_takes.rs"]
mod takes_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/price_rolling.rs"]
mod rolling_tests;
