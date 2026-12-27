use crate::whatif::cloud::Columns;
use crate::whatif::judging::Start;
use crate::whatif::mark::{MOST_TIMES, counts};
use crate::whatif::played::PlayedDay;
use crate::whatif::seen::usual_move;
use serde_json::{Value, json};
use time::Date;

pub const LINES: [&str; 10] = [
    "yesterday_high",
    "yesterday_low",
    "yesterday_close",
    "pivot",
    "r1",
    "s1",
    "r2",
    "s2",
    "r3",
    "s3",
];
const TENTHS: usize = 10;
const PERCENT: f64 = 100.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Reached {
    pub away: f64,
    pub real: bool,
    pub paths: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReachedSeen {
    pub date: Date,
    pub lines: [Reached; LINES.len()],
    pub as_far_the_other_way: [Reached; LINES.len()],
}

pub fn lines_of([high, low, close]: [f64; 3]) -> [f64; LINES.len()] {
    let pivot = (high + low + close) / 3.0;
    let wide = high - low;
    [
        high,
        low,
        close,
        pivot,
        2.0 * pivot - low,
        2.0 * pivot - high,
        pivot + wide,
        pivot - wide,
        high + 2.0 * (pivot - low),
        low - 2.0 * (high - pivot),
    ]
}

fn ends(columns: &Columns<'_>) -> Vec<[f64; 2]> {
    let mut ends = vec![[f64::INFINITY, f64::NEG_INFINITY]; columns.paths()];
    for minute in 0..columns.minutes() {
        for ([low, high], level) in ends.iter_mut().zip(columns.at(minute)) {
            let level = f64::from(*level);
            (*low, *high) = (low.min(level), high.max(level));
        }
    }
    ends
}

pub fn reached_seen<D: PlayedDay>(start: &Start<'_, D>) -> Option<ReachedSeen> {
    let yesterday = start.read.yesterday()?.logs();
    let edge = |of: fn(f64, f64) -> f64, from: f64| yesterday.iter().copied().fold(from, of).exp();
    let high = edge(f64::max, f64::NEG_INFINITY);
    let low = edge(f64::min, f64::INFINITY);
    let close = yesterday.last()?.exp();
    let index = start.known.cut().moment.index;
    let (real, paths) = (ends(&start.way.column()), ends(&start.paths.spots()));
    let usual = usual_move(
        start.known.india_vix()? / PERCENT,
        start.paths.minutes() - 1,
    );
    let of = |level: f64| {
        let holds = |[low, high]: &[f64; 2]| *low <= level && level <= *high;
        let count = paths.iter().filter(|ends| holds(ends)).count();
        Reached {
            away: (level / index).ln() / usual,
            real: holds(&real[0]),
            paths: count as f64 / paths.len() as f64,
        }
    };
    let lines = lines_of([high, low, close]);
    let is_known = lines.iter().all(|level| level.is_finite());
    is_known.then(|| ReachedSeen {
        date: start.known.date(),
        lines: lines.map(of),
        as_far_the_other_way: lines.map(|level| of(index * index / level)),
    })
}

fn table(held: &[Reached]) -> Value {
    let shares: Vec<f64> = held.iter().map(|one| one.paths).collect();
    let mut found = json!({
        "days": held.len(),
        "reached": held.iter().filter(|one| one.real).count(),
        "the_paths_say": shares.iter().sum::<f64>(),
    });
    found["right_in_95_of_100"] = json!(counts(&shares, MOST_TIMES));
    found
}

fn by_tenths(held: &[Reached]) -> Vec<Value> {
    let tenth = |one: &Reached| ((one.paths * TENTHS as f64) as usize).min(TENTHS - 1);
    let of = |at: usize| {
        let of: Vec<&Reached> = held.iter().filter(|one| tenth(one) == at).collect();
        let count = of.len() as f64;
        let real = of.iter().filter(|one| one.real).count() as f64;
        let paths: f64 = of.iter().map(|one| one.paths).sum();
        json!({
            "share": [at as f64 / TENTHS as f64, (at + 1) as f64 / TENTHS as f64],
            "lines": of.len(),
            "the_paths_say": (count > 0.0).then(|| paths / count),
            "reached": (count > 0.0).then(|| real / count),
        })
    };
    (0..TENTHS).map(of).collect()
}

pub fn reached_json(seen: &[ReachedSeen]) -> Value {
    let side = |of: &dyn Fn(&ReachedSeen) -> [Reached; LINES.len()]| {
        let each = LINES.iter().enumerate().map(|(at, name)| {
            let held: Vec<Reached> = seen.iter().map(|day| of(day)[at]).collect();
            (name.to_string(), table(&held))
        });
        let all: Vec<Reached> = seen.iter().flat_map(of).collect();
        json!({
            "each": each.collect::<serde_json::Map<String, Value>>(),
            "by_tenths": by_tenths(&all),
        })
    };
    json!({
        "judges": false,
        "lines": side(&|day| day.lines),
        "as_far_the_other_way": side(&|day| day.as_far_the_other_way),
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/reached.rs"]
mod tests;
