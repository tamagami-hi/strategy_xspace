use crate::whatif::cloud::Columns;

const HOUR: usize = 60;

pub const WHOLE: [&str; 5] = ["worst_hour", "best_hour", "there_and_back", "range", "size"];

pub fn logs(columns: &Columns<'_>, path: usize) -> Vec<f64> {
    let levels = columns.path(path).into_iter();
    let known = levels.take_while(|level| !level.is_nan());
    known.map(|level| f64::from(level).ln()).collect()
}

fn furthest_within(logs: &[f64], length: usize, sign: f64) -> f64 {
    let level = |at: usize| sign * logs[at];
    let mut before: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
    let mut furthest = 0.0_f64;
    for at in 0..logs.len() {
        while before.front().is_some_and(|first| first + length < at) {
            before.pop_front();
        }
        while before.back().is_some_and(|last| level(*last) >= level(at)) {
            before.pop_back();
        }
        before.push_back(at);
        furthest = furthest.max(level(at) - level(before[0]));
    }
    furthest
}

fn there_and_back(logs: &[f64], sign: f64) -> f64 {
    let levels: Vec<f64> = logs.iter().map(|log| sign * log).collect();
    let mut after = levels.clone();
    for at in (1..after.len()).rev() {
        after[at - 1] = after[at - 1].max(after[at]);
    }
    let (mut before, mut largest) = (f64::NEG_INFINITY, 0.0_f64);
    for (level, after) in levels.iter().zip(after) {
        before = before.max(*level);
        largest = largest.max((before - level).min(after - level));
    }
    largest
}

pub fn whole(logs: &[f64]) -> [f64; WHOLE.len()] {
    let level = |least: f64, log: &f64| (least.min(*log), least.max(*log));
    let lowest = logs
        .iter()
        .fold(f64::INFINITY, |least, log| level(least, log).0);
    let highest = logs
        .iter()
        .fold(f64::NEG_INFINITY, |most, log| level(most, log).1);
    let squares = logs.windows(2).map(|two| (two[1] - two[0]).powi(2));
    [
        furthest_within(logs, HOUR, -1.0),
        furthest_within(logs, HOUR, 1.0),
        there_and_back(logs, 1.0).max(there_and_back(logs, -1.0)),
        highest - lowest,
        squares.sum::<f64>().sqrt(),
    ]
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/ways.rs"]
mod tests;
