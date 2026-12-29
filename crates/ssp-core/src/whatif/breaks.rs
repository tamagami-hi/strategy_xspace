use crate::whatif::form::Way;
use crate::whatif::judging::Start;
use crate::whatif::luck::Stands;
use crate::whatif::mark::{MOST_TIMES, Mark, alike, counts};
use crate::whatif::seen::usual_move;
use crate::whatif::ways::logs;
use serde_json::{Value, json};
use time::Date;

const AFTER: usize = 60;
const UNTIL: usize = 300;
const WITHIN: usize = 60;
const BEYOND: f64 = 0.05;
const A_DAY: usize = 375;
const PERCENT: f64 = 100.0;
pub const LEAST_PATHS: usize = 100;
pub const SIDES: [&str; Way::ALL.len()] = ["below", "above"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Break {
    pub failed: bool,
    pub away: f64,
}

fn sign_of(way: Way) -> f64 {
    match way {
        Way::Fall => -1.0,
        Way::Rise => 1.0,
    }
}

pub fn first_break(logs: &[f64], usual: f64, way: Way) -> Option<Break> {
    let sign = sign_of(way);
    let (mut edge, mut other) = (f64::NEG_INFINITY, f64::INFINITY);
    for (at, log) in logs.iter().enumerate().take(UNTIL + 1) {
        let level = sign * log;
        if at > AFTER && level - edge >= BEYOND * usual {
            let middle = (edge + other) / 2.0;
            let after = logs.get(at + 1..=at + WITHIN)?;
            return Some(Break {
                failed: after.iter().any(|log| sign * log < middle),
                away: (sign * after[WITHIN - 1] - middle) / usual,
            });
        }
        (edge, other) = (edge.max(level), other.min(level));
    }
    None
}

pub struct WholeDays {
    pub usual: f64,
    pub real: Vec<f64>,
    pub paths: Vec<Vec<f64>>,
}

impl WholeDays {
    pub fn of<D>(start: &Start<'_, D>) -> Option<Self> {
        let vix = start.known.india_vix()? / PERCENT;
        let before = crate::whatif::paths::today(start.known);
        let before = &before.logs()[..start.paths.from];
        let whole = |after: Vec<f64>| before.iter().copied().chain(after).collect::<Vec<f64>>();
        let spots = start.paths.spots();
        Some(Self {
            usual: usual_move(vix, A_DAY),
            real: whole(logs(&start.way.column(), 0)),
            paths: (0..spots.paths())
                .map(|path| whole(logs(&spots, path)))
                .collect(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Broke {
    pub real: Option<Break>,
    pub paths: usize,
    pub failed: usize,
    pub of: usize,
    pub stands: Option<Stands>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BreaksSeen {
    pub date: Date,
    pub sides: [Broke; Way::ALL.len()],
}

pub fn breaks_seen(date: Date, days: &WholeDays) -> BreaksSeen {
    let sides = Way::ALL.map(|way| {
        let of = |logs: &Vec<f64>| first_break(logs, days.usual, way);
        let real = of(&days.real);
        let paths: Vec<Break> = days.paths.iter().filter_map(of).collect();
        let stands =
            real.map(|real| Stands::among(paths.iter().map(|broke| broke.away), real.away));
        Broke {
            real,
            paths: paths.len(),
            failed: paths.iter().filter(|broke| broke.failed).count(),
            of: days.paths.len(),
            stands: stands.filter(|_| paths.len() >= LEAST_PATHS),
        }
    });
    BreaksSeen { date, sides }
}

fn against(name: (&'static str, &str, &'static str), real: usize, shares: &[f64]) -> Mark {
    let found = (shares.len(), real as f64);
    Mark::by_luck(name, found, MOST_TIMES, |level| counts(shares, level))
}

pub fn above_the_middle(name: (&'static str, &str, &'static str), stands: &[Stands]) -> Mark {
    let above = stands.iter().filter(|day| 2 * day.under > day.of).count();
    let found = (stands.len(), above as f64);
    let band = |level: f64| alike(stands.len(), 0.5, level);
    Mark::by_luck(name, found, MOST_TIMES, band)
}

pub fn as_often(
    name: (&'static str, &str, &'static str),
    days: impl Iterator<Item = (bool, f64)>,
) -> Mark {
    let (real, shares): (Vec<bool>, Vec<f64>) = days.unzip();
    let real = real.iter().filter(|real| **real).count();
    against(name, real, &shares)
}

pub fn breaks_json(seen: &[BreaksSeen]) -> Value {
    let marks = Way::ALL.iter().enumerate().flat_map(|(side, _)| {
        let group = SIDES[side];
        let days = || seen.iter().map(move |day| day.sides[side]);
        let broke = days().map(|day| (day.real.is_some(), day.paths as f64 / day.of as f64));
        let judged = || days().filter(|day| day.stands.is_some());
        let failed = judged().map(|day| {
            let real = day.real.is_some_and(|real| real.failed);
            (real, day.failed as f64 / day.paths as f64)
        });
        let stands: Vec<Stands> = judged().filter_map(|day| day.stands).collect();
        [
            as_often(("trap", "the range is left", group), broke),
            as_often(("trap", "the break fails", group), failed),
            above_the_middle(("trap", "further on after an hour", group), &stands),
        ]
    });
    json!(marks.map(|mark| mark.json()).collect::<Vec<Value>>())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/breaks.rs"]
mod tests;
