use crate::whatif::bends_mean::Gaps;
use crate::whatif::bent::{Bending, Bent};
use crate::whatif::cut::{Cut, Point, cut};
use crate::whatif::form::After;
use crate::whatif::grown::Grown;
use crate::whatif::judge::{Judged, Missed};
use crate::whatif::make::median;
use crate::whatif::nights::{Evening, Morning};
use crate::whatif::usual::{NearDay, SmilesOfDay};
use time::macros::time;
use time::{Date, Time};

const FIRST: i32 = -100;
const LAST: i32 = 200;
const BENDS_APART: usize = 5;
pub(super) const BENDS_IN_ONE: f64 = 100.0;
const FOUR: usize = 4;
const EVEN_WITHIN: f64 = 0.05;
const OF_FOUR: f64 = 0.674_489_75 * 4.472_135_955;
const BESIDE_THE_MONEY: f64 = 0.2;
const HEIGHTS: f64 = 2.0;
pub(super) const NO_BEND: &str = "no_smile_one_usual_move_to_both_sides";
const NO_POINT: &str = "no_strike_read_by_both_smiles";
const PARTS: [Time; 2] = [time!(11:20), time!(13:25)];

pub const LENGTHS: [After; 2] = [After::Sixty, After::Long];

pub fn tried(finer: bool) -> Vec<f64> {
    let apart = match finer {
        true => 1,
        false => BENDS_APART,
    };
    (FIRST..=LAST)
        .step_by(apart)
        .map(|step| f64::from(step) / BENDS_IN_ONE)
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slice {
    Every,
    NoiseAllowed,
    StrikesAlike,
    HeightTakenOff,
    DaysLeft(usize),
    Puts,
    Calls,
    Length(After),
    From(usize),
    Night,
}

impl Slice {
    pub const ALL: [Self; 14] = [
        Self::Every,
        Self::NoiseAllowed,
        Self::StrikesAlike,
        Self::HeightTakenOff,
        Self::DaysLeft(0),
        Self::DaysLeft(1),
        Self::Puts,
        Self::Calls,
        Self::Length(LENGTHS[0]),
        Self::Length(LENGTHS[1]),
        Self::From(0),
        Self::From(1),
        Self::From(2),
        Self::Night,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Every => "every_pair",
            Self::NoiseAllowed => "with_the_noise_of_both_smiles_allowed_for",
            Self::StrikesAlike => "strikes_all_alike",
            Self::HeightTakenOff => "height_taken_off_and_not_divided_out",
            Self::DaysLeft(0) => "0_days_left",
            Self::DaysLeft(_) => "1_day_left",
            Self::Puts => "puts",
            Self::Calls => "calls",
            Self::Length(After::Sixty) => "after_60_minutes",
            Self::Length(_) => "after_135_minutes",
            Self::From(0) => "from_before_11:20",
            Self::From(1) => "from_11:20_to_13:25",
            Self::From(_) => "from_13:25_on",
            Self::Night => "over_the_night",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BendsOfDay {
    pub date: Date,
    pub days_left: usize,
    pub missed: Missed,
    pub scatter: Option<f64>,
    pub gaps: Gaps,
    pub smiles: SmilesOfDay,
    pub grown: Grown,
    sums: Vec<Sum>,
}

#[derive(Debug, Clone, PartialEq, Default)]
struct Sum {
    pairs: u32,
    errors: Vec<f64>,
}

impl Sum {
    fn add(&mut self, errors: &[f64]) {
        self.pairs += 1;
        self.errors.resize(errors.len(), 0.0);
        for (sum, error) in self.errors.iter_mut().zip(errors) {
            *sum += error;
        }
    }
}

impl BendsOfDay {
    pub fn near(&self) -> NearDay<'_> {
        NearDay {
            days_left: self.days_left,
            smiles: &self.smiles,
            grown: &self.grown,
        }
    }

    fn new(date: Date, days_left: usize) -> Self {
        Self {
            date,
            days_left,
            missed: Missed::new(),
            scatter: None,
            gaps: Gaps::default(),
            smiles: SmilesOfDay::default(),
            grown: Grown::default(),
            sums: vec![Sum::default(); Slice::ALL.len()],
        }
    }

    pub fn errors(&self, slice: Slice) -> Option<Vec<f32>> {
        let at = Slice::ALL.iter().position(|held| *held == slice)?;
        let sum = &self.sums[at];
        let mean = |error: &f64| (error / f64::from(sum.pairs)) as f32;
        (sum.pairs > 0).then(|| sum.errors.iter().map(mean).collect())
    }

    fn add(&mut self, wanted: impl Fn(Slice) -> bool, off: &Off) {
        for (slice, sum) in Slice::ALL.into_iter().zip(&mut self.sums) {
            let errors = wanted(slice).then(|| off.of(slice)).flatten();
            if let Some(errors) = errors {
                sum.add(&errors);
            }
        }
    }

    fn miss(&mut self, reason: String) {
        *self.missed.entry(reason).or_default() += 1;
    }
}

struct Strike {
    heights: f64,
    weight: f64,
    divided: Vec<f64>,
    taken_off: Vec<f64>,
}

struct Off {
    strikes: Vec<Strike>,
    noise: Vec<f64>,
}

impl Off {
    fn between(then: &Cut, now: &Cut, tried: &[f64]) -> Result<Self, &'static str> {
        let bending = Bending::of(then, now.moment.tau).ok_or(NO_BEND)?;
        let bent: Vec<Bent> = tried.iter().map(|number| bending.by(*number)).collect();
        let of = |point: &Point| {
            let (heights, real) = (point.x / now.height, point.sigma / now.height);
            let divided = bent.iter().map(|bent| {
                let shape = match bent.height() > 0.0 {
                    true => bent.at(then, heights * bent.height())? / bent.height(),
                    false => 0.0,
                };
                Some((shape - real).abs())
            });
            let taken_off = bent.iter().map(|bent| {
                let above = bent.at(then, point.x)? - bent.height();
                Some((above - (point.sigma - now.height)).abs() / then.height)
            });
            Some(Strike {
                heights,
                weight: (-0.5 * (heights / real).powi(2)).exp(),
                divided: divided.collect::<Option<_>>()?,
                taken_off: taken_off.collect::<Option<_>>()?,
            })
        };
        let asked = |point: &&Point| {
            let heights = (point.x / now.height).abs();
            (BESIDE_THE_MONEY..=HEIGHTS).contains(&heights)
        };
        let held: Vec<Strike> = now.points.iter().filter(asked).filter_map(of).collect();
        match held.is_empty() {
            true => Err(NO_POINT),
            false => Ok(Self {
                strikes: held,
                noise: bent.iter().map(Bent::noise).collect(),
            }),
        }
    }

    fn of(&self, slice: Slice) -> Option<Vec<f64>> {
        let asked = self.strikes.iter().filter(|strike| match slice {
            Slice::Puts => strike.heights < 0.0,
            Slice::Calls => strike.heights > 0.0,
            _ => true,
        });
        let (mut errors, mut weights) = (Vec::new(), 0.0);
        for strike in asked {
            let (weight, off) = match slice {
                Slice::StrikesAlike => (1.0, &strike.divided),
                Slice::HeightTakenOff => (strike.weight, &strike.taken_off),
                _ => (strike.weight, &strike.divided),
            };
            errors.resize(off.len(), 0.0);
            for (sum, off) in errors.iter_mut().zip(off) {
                *sum += weight * off;
            }
            weights += weight;
        }
        errors.iter_mut().for_each(|sum| *sum /= weights);
        if slice == Slice::NoiseAllowed {
            for (sum, noise) in errors.iter_mut().zip(&self.noise) {
                *sum /= noise;
            }
        }
        (weights > 0.0).then_some(errors)
    }
}

fn scatter(cut: &Cut) -> impl Iterator<Item = f64> + '_ {
    let within = |point: &&Point| (point.x / cut.height).abs() <= HEIGHTS;
    let points: Vec<Point> = cut.points.iter().filter(within).copied().collect();
    let found = points.windows(FOUR).filter_map(|four| {
        let gaps = [1, 2, 3].map(|at| four[at].x - four[at - 1].x);
        let beside = gaps
            .iter()
            .all(|gap| (gap / gaps[0] - 1.0).abs() < EVEN_WITHIN);
        let one_side = four[0].x >= 0.0 || four[FOUR - 1].x < 0.0;
        let [a, b, c, d] = [0, 1, 2, 3].map(|at| four[at].sigma);
        let off = (a - 3.0 * b + 3.0 * c - d).abs() / cut.height;
        (beside && one_side).then_some(off / OF_FOUR)
    });
    found.collect::<Vec<f64>>().into_iter()
}

pub fn bends_of(day: &Judged, start_every: u64, finer: bool) -> BendsOfDay {
    let tried = tried(finer);
    let mut found = BendsOfDay::new(day.day.date, day.day.days_left);
    found.missed.clone_from(&day.unread);
    let mut scattered = Vec::new();
    let parts = PARTS.map(|part| crate::clock::unix_second(day.day.date, part));
    for start in day.starts(start_every) {
        let ends = LENGTHS.map(|after| (after, after.end(start, day.hours.close)));
        let ends = ends
            .into_iter()
            .filter_map(|(after, end)| Some((after, end?)));
        let ends: Vec<_> = ends
            .filter(|(_, end)| day.is_before_the_average(*end))
            .collect();
        let then = day.cut(start);
        if let Some(then) = then
            .as_ref()
            .ok()
            .filter(|_| day.is_before_the_average(start))
        {
            found.smiles.add(then);
        }
        if ends.is_empty() {
            continue;
        }
        let then = match then {
            Ok(then) => then,
            Err(reason) => {
                found.miss(format!("start_{reason}"));
                continue;
            }
        };
        scattered.extend(scatter(&then));
        for (after, end) in ends {
            let now = match day.cut(end) {
                Ok(now) => now,
                Err(reason) => {
                    found.miss(format!("end_{reason}"));
                    continue;
                }
            };
            let wanted = |slice| match slice {
                Slice::Every | Slice::NoiseAllowed => true,
                Slice::StrikesAlike | Slice::HeightTakenOff => true,
                Slice::Puts | Slice::Calls => true,
                Slice::DaysLeft(days) => days == day.day.days_left,
                Slice::Length(asked) => asked == after,
                Slice::From(part) => part == parts.partition_point(|from| *from <= start),
                Slice::Night => false,
            };
            match Off::between(&then, &now, &tried) {
                Ok(off) => found.add(wanted, &off),
                Err(reason) => found.miss(reason.to_string()),
            }
            found.grown.add(&then, &now);
            match found.gaps.add(&then, &now) {
                Err(reason) if reason != NO_BEND => found.miss(reason.to_string()),
                _ => {}
            }
        }
    }
    found.scatter = median(scattered);
    found
}

pub fn over_the_night(evening: &Evening, morning: &Morning, finer: bool) -> BendsOfDay {
    let mut found = BendsOfDay::new(evening.day.date, evening.day.days_left);
    let now = || {
        let to = evening.timed.moment(&morning.minutes, morning.second);
        let now = cut(&morning.prices, to.ok_or("no_index")?);
        now.map_err(|reason| reason.name())
    };
    let off = now().and_then(|now| Off::between(&evening.cut, &now, &tried(finer)));
    match off {
        Ok(off) => found.add(|slice| slice == Slice::Night, &off),
        Err(reason) => found.miss(format!("night_{reason}")),
    }
    found
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/bends.rs"]
pub(crate) mod tests;
