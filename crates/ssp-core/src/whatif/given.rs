use crate::whatif::behind::Behind;
use crate::whatif::equations::solved;
use crate::whatif::known::Known;
use crate::whatif::mover::Mover;
use crate::whatif::paths::{Paths, today};
use crate::whatif::shares::BANKS;

pub const HOUR: usize = 60;
pub const LEARNS_AT: [usize; 5] = [30, 90, 150, 210, 270];
pub const BETWEEN: [usize; 5] = [60, 120, 180, 240, LATEST];
pub const LATEST: usize = 300;
const LEAST_HOURS: usize = 500;
const LARGE: f64 = 2.0;
const FURTHEST: [f64; 2] = [4.0, 3.0];
const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hour {
    pub moved: f64,
    pub rest: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Learnt {
    pub usual: f64,
    with: [f64; 3],
    around: [f64; 2],
}

fn fitted<const N: usize>(lines: impl Iterator<Item = ([f64; N], f64)>) -> Option<[f64; N]> {
    let mut rows = vec![vec![0.0; N + 1]; N];
    for (line, came) in lines {
        for (row, by) in rows.iter_mut().zip(line) {
            for (sum, value) in row.iter_mut().zip(line.into_iter().chain([came])) {
                *sum += by * value;
            }
        }
    }
    solved(rows)?.try_into().ok()
}

fn parts(moved: f64, usual: f64) -> [f64; 3] {
    let large = LARGE * usual;
    [moved, (moved - large).max(0.0), (moved + large).min(0.0)]
}

impl Learnt {
    pub fn of(hours: &[Hour]) -> Option<Self> {
        if hours.len() < LEAST_HOURS {
            return None;
        }
        let squares: f64 = hours.iter().map(|hour| hour.moved.powi(2)).sum();
        let count = hours.len() as f64;
        let usual = (squares / count).sqrt();
        let lines = hours.iter();
        let with = fitted(lines.map(|hour| (parts(hour.moved, usual), hour.rest)))?;
        let learnt = Self {
            usual,
            with,
            around: [1.0, 0.0],
        };
        let apart = |hour: &Hour| (hour.rest - learnt.comes_along(hour.moved)).abs();
        let lines = hours.iter();
        let around = fitted(lines.map(|hour| ([1.0, hour.moved.abs()], apart(hour))))?;
        let level = hours.iter().map(apart).sum::<f64>() / count;
        let around = if around[1] < 0.0 {
            [level, 0.0]
        } else {
            around
        };
        (around[0] > 0.0).then_some(Self { around, ..learnt })
    }

    pub fn comes_along(&self, moved: f64) -> f64 {
        let parts = parts(moved, self.usual).into_iter().zip(self.with);
        parts.map(|(part, with)| part * with).sum()
    }

    pub fn spread(&self, moved: f64) -> f64 {
        self.around[0] + self.around[1] * moved.abs()
    }
}

pub fn hours_then(behind: &Behind, mover: &Mover) -> Vec<Hour> {
    let of = |(place, at): (usize, usize)| {
        let (walk, span) = (&behind.walks()[place], (at, at + HOUR));
        let unit = behind.unit_then(place, span)?;
        let weight = mover.weight(walk.date)?;
        let own = mover.moved(walk.date, span)?;
        let index = walk.logs()[span.1] - walk.logs()[span.0];
        Some(Hour {
            moved: own / (mover.relative_size(walk.date)? * unit),
            rest: (index - weight * own) / ((1.0 - weight) * unit),
        })
    };
    let days = 0..behind.walks().len();
    let hours = days.flat_map(|place| LEARNS_AT.map(|at| (place, at)));
    hours.filter_map(of).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Refused {
    BeyondTested,
    NoWeight,
    NoPrices,
    TooFewHours,
    TooLate,
    NoVix,
}

impl Refused {
    pub fn name(self) -> &'static str {
        match self {
            Self::BeyondTested => "beyond_tested",
            Self::NoWeight => "no_weight",
            Self::NoPrices => "no_prices",
            Self::TooFewHours => "too_few_hours",
            Self::TooLate => "too_late",
            Self::NoVix => "no_vix",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Given {
    pub wanted: Vec<usize>,
    pub ends: Vec<f64>,
    pub by: Vec<f64>,
    pub usual_hours: f64,
    pub own_weight: f64,
    pub comes_along: f64,
    part: Vec<f64>,
}

struct Asked {
    span: (usize, usize),
    unit: f64,
    weight: f64,
    relative: f64,
}

fn furthest(mover: &Mover) -> f64 {
    FURTHEST[usize::from(mover.name == BANKS)]
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reach {
    pub weight: f64,
    pub usual: f64,
    pub furthest: f64,
}

pub fn reach(
    around: (&Known, &Behind),
    from: usize,
    (mover, learnt): (&Mover, Option<&Learnt>),
) -> Result<Reach, Refused> {
    let asked = Asked::of(around, from, mover)?;
    let learnt = learnt.ok_or(Refused::TooFewHours)?;
    let usual = learnt.usual * asked.relative * asked.unit;
    Ok(Reach {
        weight: asked.weight,
        usual,
        furthest: usual * furthest(mover),
    })
}

pub fn given(
    (known, behind): (&Known, &Behind),
    drawn: &Paths,
    (mover, learnt): (&Mover, Option<&Learnt>),
    moved: f64,
) -> Result<Given, Refused> {
    let asked = Asked::of((known, behind), drawn.from, mover)?;
    let span = asked.span;
    let learnt = learnt.ok_or(Refused::TooFewHours)?;
    let units = moved / (asked.relative * asked.unit);
    let usual_hours = units / learnt.usual;
    if usual_hours.abs() > furthest(mover) {
        return Err(Refused::BeyondTested);
    }
    let others = (1.0 - asked.weight) * asked.unit;
    let (own_weight, comes_along) = (asked.weight * moved, others * learnt.comes_along(units));
    let of = |path: usize| {
        let (ends, own, rest) = asked.carried(behind, drawn, mover, path)?;
        let then = own / asked.unit;
        let narrower = learnt.spread(units) / learnt.spread(then);
        let left = rest - others * learnt.comes_along(then);
        let answer = own_weight + comes_along + left * narrower;
        Some((path, ends, answer - ends))
    };
    let found: Vec<(usize, f64, f64)> = (0..drawn.count).filter_map(of).collect();
    if 2 * found.len() < drawn.count {
        return Err(Refused::NoPrices);
    }
    let whole = behind.usual(1.0, span).powi(2);
    let part = (span.0..=span.1).map(|to| behind.usual(1.0, (span.0, to)).powi(2) / whole);
    Ok(Given {
        wanted: found.iter().map(|(path, _, _)| *path).collect(),
        ends: found.iter().map(|(_, ends, _)| *ends).collect(),
        by: found.iter().map(|(_, _, by)| *by).collect(),
        usual_hours,
        own_weight,
        comes_along,
        part: part.collect(),
    })
}

impl Asked {
    fn of((known, behind): (&Known, &Behind), from: usize, mover: &Mover) -> Result<Self, Refused> {
        if from > LATEST {
            return Err(Refused::TooLate);
        }
        let span = (from, from + HOUR);
        let vix = known.india_vix().ok_or(Refused::NoVix)? / PERCENT;
        Ok(Self {
            span,
            unit: behind.unit((&today(known).logs()[..=span.0], vix), span),
            weight: mover.weight(known.date()).ok_or(Refused::NoWeight)?,
            relative: mover.relative_size(known.date()).ok_or(Refused::NoPrices)?,
        })
    }

    fn carried(
        &self,
        behind: &Behind,
        drawn: &Paths,
        mover: &Mover,
        path: usize,
    ) -> Option<(f64, f64, f64)> {
        let (from, until) = self.span;
        let level = |minute: usize| f64::from(drawn.spot(minute - from)[path]);
        let (mut own, mut rest) = (0.0, 0.0);
        for taken in drawn.runs.iter().filter(|taken| taken.run.from < until) {
            let (began, ended) = (taken.run.from, taken.run.to.min(until));
            let then = behind.walk(&behind.lenders(taken.run)[taken.taken[path] as usize]);
            let steps = |logs: &dyn Fn(usize) -> f64| -> f64 {
                let steps = (began + 1..=ended).map(|minute| logs(minute) - logs(minute - 1));
                steps.map(f64::abs).sum()
            };
            let theirs = steps(&|minute| then.logs()[minute]);
            let here = steps(&|minute| level(minute).ln());
            let times = if theirs > 0.0 { here / theirs } else { 0.0 };
            let weight = mover.weight(then.date)?;
            let moved = mover.moved(then.date, (began, ended))?;
            let index = then.logs()[ended] - then.logs()[began];
            own += times * moved / mover.relative_size(then.date)?;
            rest += times * (index - weight * moved) / (1.0 - weight) * (1.0 - self.weight);
        }
        let ends = (level(until) / level(from)).ln();
        (!ends.is_nan()).then_some((ends, own, rest))
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Bend<'a> {
    pub drawn: &'a Paths,
    pub given: &'a Given,
}

impl Bend<'_> {
    pub(super) fn level(&self, path: usize, minute: usize) -> Option<f64> {
        let part = self.given.part.get(minute)?;
        let level = self.drawn.spot(minute)[self.given.wanted[path]];
        Some(f64::from(level) * (self.given.by[path] * part).exp())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/given.rs"]
pub(crate) mod tests;
