use crate::whatif::equations::solved;
use crate::whatif::walk::{FIRST_MOVE, Walk, Walks};

const ASKED: usize = 7;
const NUMBERS: usize = 2 * ASKED;
const ONE: usize = 0;
const LAST_HOUR: usize = 1;
const SO_FAR: usize = 2;
const YESTERDAY: usize = 5;
const WEEK: usize = 6;
const HOUR: usize = 60;
const STARTS: [usize; 2] = [30, 330];
const STARTS_EVERY: usize = 30;
pub const SHORTEST_LEFT: usize = 30;
const MIDDLE: f64 = 200.0;
const REACH: f64 = 150.0;
const MOST_HOURS: f64 = 6.0;
const STANDS_STILL: f64 = 1e-3;
const HALF_AFTER_DAYS: f64 = 125.0;
const LEAST_DAYS: usize = 100;
const HELD_BACK: f64 = 1e-3;
const REMEMBERS_AT_MOST: f64 = 0.95;

type Asked = [f64; ASKED];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lately {
    pub yesterday: f64,
    pub week: f64,
}

impl Lately {
    pub fn of(sizes: &[f64]) -> Option<Self> {
        Some(Self {
            yesterday: *sizes.last()?,
            week: sizes.iter().sum::<f64>() / sizes.len() as f64,
        })
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Stand<'a> {
    pub logs: &'a [f64],
    pub at: usize,
    pub vix: f64,
    pub lately: Option<Lately>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Usual(Vec<f64>);

impl Usual {
    fn of(days: &[Walk]) -> Self {
        Self::of_those(days, |_| true)
    }

    pub(super) fn of_those(days: &[Walk], counts: impl Fn(usize) -> bool) -> Self {
        let longest = days.iter().map(Walk::last).max().unwrap_or_default();
        let (mut sums, mut weights) = (vec![0.0; longest + 1], vec![0.0; longest + 1]);
        for (_, weight, day) in remembered(days).filter(|(place, _, _)| counts(*place)) {
            let Some(vix) = day.vix(STARTS[0]) else {
                continue;
            };
            for at in FIRST_MOVE..=day.last() {
                sums[at] += weight * day.squares(at - 1, at) / (vix * vix);
                weights[at] += weight;
            }
        }
        let mut total = 0.0;
        let means = sums.iter().zip(&weights).map(|(sum, weight)| {
            total += if *weight > 0.0 { sum / weight } else { 0.0 };
            total
        });
        Self(means.collect())
    }

    pub fn between(&self, from: usize, to: usize) -> f64 {
        let last = self.0.len() - 1;
        self.0[to.min(last)] - self.0[from.min(last)]
    }

    pub fn sizes(&self, days: &[Walk]) -> Vec<f64> {
        let of = |day: &Walk| day.squares(0, day.last()) / self.between(0, day.last());
        days.iter().map(of).collect()
    }

    pub fn lately(&self, week: &[Walk]) -> Option<Lately> {
        Lately::of(&self.sizes(week))
    }
}

fn remembered(days: &[Walk]) -> impl Iterator<Item = (usize, f64, &Walk)> {
    let since = (0..days.len()).rev().map(|since| since as f64);
    let weight = |since: f64| 0.5_f64.powf(since / HALF_AFTER_DAYS);
    let days = since.map(weight).zip(days).enumerate();
    let days = days.map(|(place, (weight, day))| (place, weight, day));
    days.filter(|(_, _, day)| !day.stood_still())
}

pub(super) fn half_log(ratio: f64) -> f64 {
    (ratio + STANDS_STILL).ln() / 2.0
}

fn came(usual: &Usual, day: &Walk, (at, to): (usize, usize), vix: f64) -> f64 {
    half_log(day.squares(at, to) / (vix * vix * usual.between(at, to)))
}

fn hour_of(at: usize) -> f64 {
    let at = at.clamp(STARTS[0], STARTS[1]) as f64;
    (at - MIDDLE) / REACH
}

fn asked(usual: &Usual, stand: &Stand<'_>) -> Asked {
    let Stand {
        logs,
        at,
        vix,
        lately,
    } = *stand;
    let since = at.saturating_sub(HOUR).max(FIRST_MOVE - 1);
    let squares = |from: usize| -> f64 {
        let moves = logs[from.min(at)..=at].windows(2);
        moves.map(|two| (two[1] - two[0]).powi(2)).sum()
    };
    let expected = |from: usize| vix * vix * usual.between(from, at);
    let size = |from: usize| match expected(from) > 0.0 {
        true => half_log(squares(from) / expected(from)),
        false => 0.0,
    };
    let hours = match expected(since) > 0.0 {
        true => (logs[at] - logs[since.min(at)]) / expected(since).sqrt(),
        false => 0.0,
    };
    let of_days = |days: f64| half_log(days / (vix * vix));
    [
        1.0,
        size(since),
        size(FIRST_MOVE - 1),
        (-hours).clamp(0.0, MOST_HOURS),
        hours.clamp(0.0, MOST_HOURS),
        lately.map_or(0.0, |lately| of_days(lately.yesterday)),
        lately.map_or(0.0, |lately| of_days(lately.week)),
    ]
}

fn on_the_line(asked: Asked, at: usize) -> [f64; NUMBERS] {
    std::array::from_fn(|number| match number < ASKED {
        true => asked[number],
        false => asked[number - ASKED] * hour_of(at),
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct SizeFormula {
    usual: Usual,
    numbers: [f64; NUMBERS],
    held: [(f64, f64); ASKED],
    knows_lately: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InParts {
    pub rest: f64,
    pub today: f64,
}

struct Sums {
    rows: Vec<Vec<f64>>,
    held: [(f64, f64); ASKED],
    days: usize,
}

impl Sums {
    fn new() -> Self {
        Self {
            rows: vec![vec![0.0; NUMBERS + 1]; NUMBERS],
            held: [(f64::INFINITY, f64::NEG_INFINITY); ASKED],
            days: 0,
        }
    }

    fn add(&mut self, weight: f64, asked: Asked, (at, came): (usize, f64)) {
        for (held, asked) in self.held.iter_mut().zip(asked) {
            *held = (held.0.min(asked), held.1.max(asked));
        }
        let line = on_the_line(asked, at);
        for (row, by) in self.rows.iter_mut().zip(line) {
            for (sum, value) in row.iter_mut().zip(line.into_iter().chain([came])) {
                *sum += weight * by * value;
            }
        }
    }

    fn numbers(mut self) -> Option<[f64; NUMBERS]> {
        let back = HELD_BACK * self.rows[ONE][ONE];
        for (at, row) in self.rows.iter_mut().enumerate() {
            row[at] += back;
        }
        solved(self.rows)?.try_into().ok()
    }
}

impl SizeFormula {
    pub fn made(walks: &Walks, run: usize, knows_lately: bool) -> Option<Self> {
        let days = walks.days();
        let usual = Usual::of(days);
        let mut sums = Sums::new();
        for (place, weight, day) in remembered(days) {
            let lately = walks.week_before(place).and_then(|week| usual.lately(week));
            if knows_lately && lately.is_none() {
                continue;
            }
            let read = sums.day(&usual, (weight, day), lately.filter(|_| knows_lately), run);
            sums.days += usize::from(read);
        }
        let (days, held) = (sums.days, sums.held);
        let numbers = (days >= LEAST_DAYS).then(|| sums.numbers())??;
        Some(Self {
            usual,
            numbers,
            held,
            knows_lately,
        })
    }

    pub fn usual(&self) -> &Usual {
        &self.usual
    }

    pub fn size(&self, stand: &Stand<'_>) -> f64 {
        let told: f64 = self.told(stand).iter().sum();
        stand.vix * told.exp()
    }

    pub fn in_parts(&self, stand: &Stand<'_>) -> InParts {
        let told = self.told(stand);
        InParts {
            rest: told[ONE] + told[YESTERDAY] + told[WEEK],
            today: told[LAST_HOUR..YESTERDAY].iter().sum(),
        }
    }

    pub fn came(&self, day: &Walk, run: (usize, usize), vix: f64) -> f64 {
        came(&self.usual, day, run, vix)
    }

    fn told(&self, stand: &Stand<'_>) -> Asked {
        let mut asked = asked(&self.usual, stand);
        if !self.knows_lately {
            (asked[YESTERDAY], asked[WEEK]) = (0.0, 0.0);
        }
        for (value, (least, most)) in asked.iter_mut().zip(self.held) {
            *value = value.clamp(least, most);
        }
        let hour = hour_of(stand.at);
        let mut numbers: Asked =
            std::array::from_fn(|at| self.numbers[at] + hour * self.numbers[at + ASKED]);
        let remembers = numbers[LAST_HOUR] + numbers[SO_FAR];
        if remembers > REMEMBERS_AT_MOST {
            numbers[LAST_HOUR] *= REMEMBERS_AT_MOST / remembers;
            numbers[SO_FAR] *= REMEMBERS_AT_MOST / remembers;
        }
        std::array::from_fn(|at| numbers[at] * asked[at])
    }

    pub fn movement(&self, stand: &Stand<'_>, to: usize) -> f64 {
        self.size(stand) * self.usual.between(stand.at, to).sqrt()
    }
}

impl Sums {
    fn day(
        &mut self,
        usual: &Usual,
        (weight, day): (f64, &Walk),
        lately: Option<Lately>,
        run: usize,
    ) -> bool {
        let mut read = false;
        for at in (STARTS[0]..=STARTS[1]).step_by(STARTS_EVERY) {
            let to = (at + run).min(day.last());
            if to < at + SHORTEST_LEFT {
                continue;
            }
            let Some(vix) = day.vix(at) else {
                continue;
            };
            let stand = Stand {
                logs: day.logs(),
                at,
                vix,
                lately,
            };
            let came = came(usual, day, (at, to), vix);
            self.add(weight, asked(usual, &stand), (at, came));
            read = true;
        }
        read
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/size.rs"]
pub(crate) mod tests;
