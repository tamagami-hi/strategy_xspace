use crate::sweep::seeded::SplitMix64;
use crate::whatif::equations::solved;
use crate::whatif::judging::Start;
use crate::whatif::mark::{MOST_TIMES, alike};
use crate::whatif::ways::{WHOLE, logs, whole};
use serde_json::{Value, json};
use std::collections::BTreeSet;
use time::Date;

pub const SHOWN: usize = 6;
pub const PACKS: usize = 30;
const OTHERS: usize = 4;
pub const TRAITS: usize = WHOLE.len() + OTHERS;
const PERCENT: f64 = 100.0;
const FIVE: usize = 5;

#[derive(Debug, Clone, PartialEq)]
pub struct BlindSeen {
    pub date: Date,
    pub real_at: usize,
    pub ways: Vec<Vec<f64>>,
    pub traits: Vec<[f64; TRAITS]>,
}

fn traits(logs: &[f64], usual: f64) -> [f64; TRAITS] {
    let moves: Vec<f64> = logs.windows(2).map(|two| two[1] - two[0]).collect();
    let squares = |of: &[f64]| of.iter().map(|step| step * step).sum::<f64>();
    let (all, count) = (squares(&moves), moves.len() as f64);
    let size = all.sqrt();
    let next: f64 = moves.windows(2).map(|two| two[0] * two[1]).sum();
    let [worst, best, back, range, _] = whole(logs);
    let largest = moves
        .iter()
        .fold(0.0_f64, |most, step| most.max(step.abs()));
    let mean = moves.iter().map(|step| step.abs()).sum::<f64>() / count;
    let found = [
        worst / usual,
        best / usual,
        back / usual,
        range / usual,
        size / usual,
        squares(&moves[..moves.len() / 2]) / all,
        next / all,
        largest / size,
        mean * count.sqrt() / size,
    ];
    found.map(|of| if of.is_finite() { of } else { 0.0 })
}

pub fn blind_seen<D>(start: &Start<'_, D>) -> Option<BlindSeen> {
    let (known, paths) = (start.known, start.paths);
    let usual = start.behind.usual(
        known.india_vix()? / PERCENT,
        (paths.from, start.behind.close()),
    );
    let mut dice = SplitMix64::new(known.second());
    let mut drawn = BTreeSet::new();
    while drawn.len() < (SHOWN - 1).min(paths.count) {
        drawn.insert(dice.below(paths.count as u64) as usize);
    }
    let spots = paths.spots();
    let mut ways: Vec<Vec<f64>> = drawn.iter().map(|path| logs(&spots, *path)).collect();
    let real_at = dice.below(ways.len() as u64 + 1) as usize;
    ways.insert(real_at, logs(&start.way.column(), 0));
    Some(BlindSeen {
        date: known.date(),
        real_at,
        traits: ways.iter().map(|way| traits(way, usual)).collect(),
        ways,
    })
}

fn beside_the_day(day: &BlindSeen) -> Vec<[f64; TRAITS]> {
    let count = day.traits.len() as f64;
    let mean: [f64; TRAITS] =
        std::array::from_fn(|of| day.traits.iter().map(|way| way[of]).sum::<f64>() / count);
    let each = day.traits.iter();
    each.map(|way| std::array::from_fn(|of| way[of] - mean[of]))
        .collect()
}

fn learned(days: &[&BlindSeen]) -> Option<Vec<f64>> {
    let mut rows = vec![vec![0.0; TRAITS + 1]; TRAITS];
    for day in days {
        for (at, way) in beside_the_day(day).iter().enumerate() {
            let is_real = f64::from(u8::from(at == day.real_at));
            for (row, one) in rows.iter_mut().zip(way) {
                for (sum, other) in row.iter_mut().zip(way) {
                    *sum += one * other;
                }
                row[TRAITS] += one * is_real;
            }
        }
    }
    solved(rows)
}

fn picked(day: &BlindSeen, weights: &[f64]) -> usize {
    let score = |way: &[f64; TRAITS]| -> f64 {
        way.iter()
            .zip(weights)
            .map(|(of, weight)| of * weight)
            .sum()
    };
    let ways = beside_the_day(day);
    let each = ways.iter().map(score).enumerate();
    let most = each.max_by(|a, b| a.1.total_cmp(&b.1));
    most.map_or(0, |(at, _)| at)
}

pub fn told_apart(seen: &[BlindSeen]) -> Option<(usize, usize)> {
    let half = |odd: usize| -> Vec<&BlindSeen> {
        let days = seen.iter().enumerate();
        days.filter(|(at, _)| at % 2 == odd)
            .map(|(_, day)| day)
            .collect()
    };
    let mut right = 0;
    for (learns, asked) in [(0, 1), (1, 0)] {
        let weights = learned(&half(learns))?;
        let asked = half(asked);
        let found = asked
            .iter()
            .filter(|day| picked(day, &weights) == day.real_at);
        right += found.count();
    }
    Some((right, seen.len()))
}

pub fn told_apart_json(seen: &[BlindSeen]) -> Value {
    let found = told_apart(seen);
    let band = |days: usize| alike(days, 1.0 / SHOWN as f64, MOST_TIMES);
    json!({
        "judges": false,
        "shown_a_day": SHOWN,
        "days": seen.len(),
        "the_real_one_found": found.map(|(right, _)| right),
        "by_luck": found.map(|(_, days)| days as f64 / SHOWN as f64),
        "right_in_95_of_100": found.map(|(_, days)| band(days)),
    })
}

pub fn packs(seen: &[BlindSeen]) -> [Value; 2] {
    let mut order: Vec<(u64, &BlindSeen)> = seen
        .iter()
        .map(|day| {
            let by = u64::from(day.date.to_julian_day().unsigned_abs());
            (SplitMix64::new(by).next_u64(), day)
        })
        .collect();
    order.sort_by_key(|(by, _)| *by);
    order.truncate(PACKS);
    let percent = |way: &Vec<f64>| -> Vec<f64> {
        let each = way.iter().step_by(FIVE);
        each.map(|log| (((log - way[0]).exp() - 1.0) * PERCENT * PERCENT).round() / PERCENT)
            .collect()
    };
    let shown = order.iter().enumerate().map(|(at, (_, day))| {
        let ways: Vec<Vec<f64>> = day.ways.iter().map(percent).collect();
        json!({"pack": at + 1, "every_minutes": FIVE, "percent": ways})
    });
    let key = order.iter().enumerate();
    let key = key.map(|(at, (_, day))| {
        json!({"pack": at + 1, "real": day.real_at + 1, "date": day.date.to_string()})
    });
    let [shown, key]: [Vec<Value>; 2] = [shown.collect(), key.collect()];
    [json!({"packs": shown}), json!({"packs": key})]
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/blind.rs"]
mod tests;
