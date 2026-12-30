use crate::whatif::luck::{Stands, band};
use crate::whatif::mark::MOST_TIMES;
use crate::whatif::walk::Walk;
use crate::whatif::ways::whole;
use serde_json::{Value, json};
use time::Date;

pub const BEFORE: usize = 60;
const REACHES_BACK: i64 = 120;
const SIZE: usize = 4;
const ONE_IN: f64 = 100.0;
const OUTER: [(&str, usize); 2] = [("outer_5_in_100", 20), ("outer_10_in_100", 10)];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Morning {
    Calm,
    Mixed,
    Lively,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Middles {
    pub vix: f64,
    pub so_far: f64,
    pub rest: f64,
}

fn middle(mut values: Vec<f64>) -> f64 {
    values.sort_by(f64::total_cmp);
    let half = values.len() / 2;
    (values[half] + values[(values.len() - 1) / 2]) / 2.0
}

impl Middles {
    pub fn of(walks: &[Walk], date: Date, (start, to): (usize, usize)) -> Option<Self> {
        let held = walks.iter().rev().filter(|walk| walk.holds(0, to));
        let held = held.filter_map(|walk| Some((walk, walk.vix(start)?)));
        let days: Vec<(&Walk, f64)> = held.take(BEFORE).collect();
        let (first, _) = days.get(BEFORE - 1)?;
        let size = |from: usize, to: usize| {
            let sizes = days.iter().map(|(walk, _)| walk.squares(from, to).sqrt());
            middle(sizes.collect())
        };
        ((date - first.date).whole_days() <= REACHES_BACK).then(|| Self {
            vix: middle(days.iter().map(|(_, vix)| *vix).collect()),
            so_far: size(0, start),
            rest: size(start, to),
        })
    }

    pub fn morning(&self, vix: f64, so_far: f64) -> Morning {
        match (vix < self.vix, so_far < self.so_far) {
            (true, true) => Morning::Calm,
            _ if vix > self.vix && so_far > self.so_far => Morning::Lively,
            _ => Morning::Mixed,
        }
    }

    pub fn woke(&self, rest: &[f64]) -> Option<f64> {
        let moved = rest.last()? - rest.first()?;
        (whole(rest)[SIZE] > self.rest).then_some(moved)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathsWoke {
    pub share: f64,
    pub fell: f64,
    pub squares: [f64; 2],
}

fn down_and_up(moved: f64) -> [f64; 2] {
    [moved.min(0.0).powi(2), moved.max(0.0).powi(2)]
}

impl PathsWoke {
    pub fn of(middles: &Middles, paths: &[Vec<f64>]) -> Self {
        let woke = paths.iter().filter_map(|rest| middles.woke(rest));
        let moved: Vec<f64> = woke.collect();
        let share = |count: usize, of: usize| match of {
            0 => 0.0,
            of => count as f64 / of as f64,
        };
        let sides = moved.iter().map(|moved| down_and_up(*moved));
        let squares = sides.fold([0.0; 2], |sum, side| [sum[0] + side[0], sum[1] + side[1]]);
        Self {
            share: share(moved.len(), paths.len()),
            fell: share(
                moved.iter().filter(|moved| **moved < 0.0).count(),
                moved.len(),
            ),
            squares: squares.map(|sum| sum / moved.len().max(1) as f64),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Waking {
    pub morning: Morning,
    pub real: Option<f64>,
    pub paths: PathsWoke,
    pub closed: Option<Stands>,
}

fn beside(days: usize, shares: &[f64]) -> Value {
    json!({
        "days": days,
        "the_paths_say": shares.iter().sum::<f64>(),
        "by_luck": band(shares, MOST_TIMES),
    })
}

fn in_a_hundred([down, up]: [f64; 2]) -> Option<f64> {
    (down + up > 0.0).then(|| ONE_IN * down / (down + up))
}

fn closed_beyond(days: &[(Date, Waking)]) -> Value {
    let closed: Vec<Stands> = days.iter().filter_map(|(_, day)| day.closed).collect();
    let beyond = OUTER.map(|(named, one_in)| {
        let due = vec![1.0 / one_in as f64; closed.len()];
        let count = |is: fn(Stands, usize) -> bool| {
            let days = closed.iter().filter(|stands| is(**stands, one_in));
            beside(days.count(), &due)
        };
        let sides = json!({"below": count(Stands::is_below), "above": count(Stands::is_above)});
        (named.to_string(), sides)
    });
    Value::Object(beyond.into_iter().collect())
}

fn told(days: &[(Date, Waking)]) -> Value {
    let all: Vec<f64> = days.iter().map(|(_, day)| day.paths.share).collect();
    let woke = days
        .iter()
        .filter_map(|(date, day)| Some((*date, day.real?, day.paths)));
    let woke: Vec<(Date, f64, PathsWoke)> = woke.collect();
    let known: Vec<_> = woke
        .iter()
        .filter(|(.., paths)| paths.share > 0.0)
        .collect();
    let fell = known.iter().filter(|(_, moved, _)| *moved < 0.0).count();
    let shares: Vec<f64> = known.iter().map(|(.., paths)| paths.fell).collect();
    let sum = |sides: &dyn Fn(f64, &PathsWoke) -> [f64; 2]| {
        let sides = known.iter().map(|(_, moved, paths)| sides(*moved, paths));
        sides.fold([0.0; 2], |sum, side| [sum[0] + side[0], sum[1] + side[1]])
    };
    let real = sum(&|moved, _| down_and_up(moved));
    let largest = known
        .iter()
        .max_by(|one, other| one.1.abs().total_cmp(&other.1.abs()));
    let largest = largest.filter(|_| real[0] + real[1] > 0.0);
    json!({
        "days": days.len(),
        "closed_beyond_the_paths": closed_beyond(days),
        "woke": beside(woke.len(), &all),
        "woke_and_no_path_did": woke.len() - known.len(),
        "of_these_closed_below_the_start": beside(fell, &shares),
        "of_these_by_weight": {
            "below_in_100": in_a_hundred(real),
            "the_paths_say": in_a_hundred(sum(&|_, paths| paths.squares)),
            "largest_day": largest.map(|(date, moved, _)| json!({
                "date": date.to_string(),
                "closed_below": *moved < 0.0,
                "in_100": ONE_IN * moved.powi(2) / (real[0] + real[1]),
            })),
        },
    })
}

pub fn waking_json(seen: impl Iterator<Item = (Date, Option<Waking>)>) -> Value {
    let days: Vec<(Date, Waking)> = seen.filter_map(|(date, day)| Some((date, day?))).collect();
    let of = |morning: Morning| {
        let days = days.iter().filter(|(_, day)| day.morning == morning);
        told(&days.copied().collect::<Vec<_>>())
    };
    json!({
        "calm": of(Morning::Calm),
        "mixed": of(Morning::Mixed),
        "lively": of(Morning::Lively),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/waking.rs"]
mod tests;
