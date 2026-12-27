use crate::archive::chain::columns::Side;
use crate::greeks::lanes::{Asked, Lanes, WIDE, each, prices};
use crate::whatif::average::{Moment, Settling};
use crate::whatif::behind::Behind;
use crate::whatif::between::rule_after;
use crate::whatif::cloud::Columns;
use crate::whatif::cut::{Cut, Point};
use crate::whatif::errors::Dialled;
use crate::whatif::fades::{BEND, GAP, Small, TILT};
use crate::whatif::form::Way;
use crate::whatif::growth::{Growth, gone};
use crate::whatif::known::{Known, NotKnown};
use crate::whatif::paths::Paths;
use crate::whatif::rules::{Alone, Dials, Rule};
use crate::whatif::spot::MINUTE;
use crate::whatif::still::Still;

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
    pub beyond_from: Option<usize>,
    pub unpriced: usize,
}

impl Priced {
    pub fn columns(&self) -> Columns<'_> {
        Columns::of(self.count, &self.values)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathAt {
    pub spot: f64,
    pub height: f64,
    pub grown: f64,
    pub times: f64,
    pub mean: f64,
    pub small: Small,
}

impl PathAt {
    fn widened(&self) -> f64 {
        let gap = self.small[GAP];
        1.0 + gap * (1.0 + gap / 2.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Minute {
    left: f64,
    years: f64,
    settling: Option<(f64, usize)>,
    stretch: f64,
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
            minutes.push(Minute {
                left,
                years: behind.years(ends),
                settling,
                stretch: (reach(settling.map_or(1.0, |(share, _)| share), left) / then).powf(time),
            });
        }
        let means = means(known, paths, &minutes)?;
        Ok(Self {
            paths,
            cut,
            bend: fall.bend,
            second,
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
        match &self.bend {
            None => read(x * minute.stretch) - height,
            Some(bend) => {
                let by = (gone(self.cut.moment.tau), gone(minute.left));
                let gained = |x: f64| bend.gained(height, by, x);
                read(x) - height + gained(held(x)) - gained(0.0)
            }
        }
    }

    fn slight(&self, x: f64, height: f64, small: Small) -> f64 {
        let ends = self.cut.points.first().zip(self.cut.points.last());
        let held = ends.map_or(x, |(first, last)| x.clamp(first.x, last.x));
        let place = held / height;
        let tilt = small[TILT] * place.clamp(-TILT_REACHES, TILT_REACHES);
        height * (tilt + small[BEND] * place.powi(2).min(1.0))
    }

    pub fn is_beyond(&self, strike: f64) -> bool {
        let place = self.cut.place(strike);
        let points = self.cut.points.first().zip(self.cut.points.last());
        place
            .zip(points)
            .is_none_or(|(place, (first, last))| place < first.x || place > last.x)
    }

    pub fn beyond_from(&self, strike: f64) -> Option<usize> {
        let (first, last) = self.cut.points.first().zip(self.cut.points.last())?;
        let carried = self.cut.forward / self.cut.moment.index;
        (0..self.minutes.len()).find(|at| {
            let minute = &self.minutes[*at];
            let stretch = self.bend.map_or(minute.stretch, |_| 1.0);
            let spots = self
                .paths
                .spot(*at)
                .iter()
                .zip(&self.means[at * self.paths.count..]);
            let is_beyond = |(spot, mean): &(&f32, &f32)| {
                let rest = match minute.settling {
                    None => strike,
                    Some((left, _)) => {
                        let mean = f64::from(**mean);
                        Settling::Part { left, mean }.strike(strike)
                    }
                };
                let away = (rest / (f64::from(**spot) * carried)).ln();
                let place = stretch * away / minute.left.sqrt();
                place < first.x || place > last.x
            };
            2 * spots.filter(is_beyond).count() >= self.paths.count
        })
    }

    pub fn contract(&self, contract: Contract) -> Priced {
        let count = self.paths.count;
        let mut values = vec![f32::NAN; count * self.minutes.len()];
        for (at, column) in values.chunks_mut(count).enumerate() {
            for (part, some) in column.chunks_mut(WIDE).enumerate() {
                let path = |lane: usize| part * WIDE + lane.min(some.len() - 1);
                let stands = std::array::from_fn(|lane| self.path_at(path(lane), at));
                let found = self.eight(contract, at, &stands);
                for (value, found) in some.iter_mut().zip(found) {
                    *value = found as f32;
                }
            }
        }
        Priced {
            count,
            unpriced: self.paths.without(&values),
            values,
            beyond: self.is_beyond(contract.strike),
            beyond_from: self.beyond_from(contract.strike),
        }
    }

    pub fn path_at(&self, path: usize, minute: usize) -> PathAt {
        let read = |of: &[f32]| f64::from(of[path]);
        PathAt {
            spot: read(self.paths.spot(minute)),
            height: read(self.paths.height(minute)),
            grown: read(self.paths.grown(minute)),
            times: 1.0,
            mean: read(&self.means[minute * self.paths.count..]),
            small: self.paths.small(path, minute),
        }
    }

    pub fn each(&self, contract: Contract, minute: usize, stands: &[PathAt]) -> Vec<f64> {
        let eight = |some: &[PathAt]| {
            let stands = std::array::from_fn(|lane| some[lane.min(some.len() - 1)]);
            let found = self.eight(contract, minute, &stands);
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
        self.at_the_start() * self.path_at(path, minute).widened()
    }

    fn at_the_start(&self) -> f64 {
        self.cut.forward / self.cut.moment.index
    }

    fn forward(&self, stand: &PathAt) -> f64 {
        stand.spot * self.at_the_start() * stand.widened()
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

    fn eight(&self, contract: Contract, at: usize, stands: &[PathAt; WIDE]) -> Lanes {
        let (minute, strike) = (&self.minutes[at], contract.strike);
        let sign = match contract.side {
            Side::Call => 1.0,
            Side::Put => -1.0,
        };
        let forward = each(|lane| self.forward(&stands[lane]));
        let settling = |lane: usize| minute.settling(&stands[lane]);
        let discount = (-self.cut.moment.rate * minute.years).exp();
        let worth = |by: f64| (sign * by).max(0.0) * discount;
        let rest = each(|lane| settling(lane).strike(strike));
        let away = each(|lane| (forward[lane] / rest[lane]).ln());
        let root = minute.left.sqrt();
        let sigma = each(|lane| self.volatility(minute, -away[lane] / root, &stands[lane]));
        let is_open =
            |lane: usize| minute.left > 0.0 && rest[lane] > 0.0 && settling(lane).share() > 0.0;
        let asked = |lane: usize| is_open(lane) && sigma[lane] > 0.0;
        let safe = |of: &Lanes| each(|lane| if asked(lane) { of[lane] } else { 1.0 });
        let found = prices(&Asked {
            sign,
            discount,
            forward: &forward,
            strike: &rest,
            away: &safe(&away),
            spread: &safe(&each(|lane| sigma[lane] * root)),
        });
        each(|lane| match settling(lane) {
            _ if stands[lane].spot.is_nan() => f64::NAN,
            Settling::Part { left, mean } if left <= 0.0 => worth(mean - strike),
            part if !is_open(lane) => part.share() * worth(forward[lane] - rest[lane]),
            part if asked(lane) => part.share() * found[lane],
            _ => f64::NAN,
        })
    }
}

fn means(known: &Known, paths: &Paths, minutes: &[Minute]) -> Result<Vec<f32>, NotKnown> {
    let count = paths.count;
    let mut means = vec![0.0_f32; count * minutes.len()];
    let mut sums = vec![0.0_f64; count];
    let mut summed = 0_usize;
    for (at, minute) in minutes.iter().enumerate() {
        let Some((_, passed)) = minute.settling else {
            continue;
        };
        if at == 0 {
            let Settling::Part { mean, .. } = known.moment().settling else {
                return Err(NotKnown::NoIndex);
            };
            sums.fill(mean * passed as f64);
        } else {
            for (sum, spot) in sums.iter_mut().zip(paths.spot(at)) {
                *sum += f64::from(*spot);
            }
        }
        summed = summed.max(passed);
        for (mean, sum) in means[at * count..].iter_mut().zip(&sums) {
            *mean = (sum / summed as f64) as f32;
        }
    }
    Ok(means)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/price.rs"]
pub(crate) mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/price_takes.rs"]
mod takes_tests;
