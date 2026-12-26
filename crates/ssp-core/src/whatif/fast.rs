use crate::whatif::form::Way;
use crate::whatif::judge::FIRST_START;
use crate::whatif::spot::{Hours, Minutes};

pub const FAST: f64 = 0.0075;
pub const FASTER: f64 = 0.01;
const HOUR: u64 = 3600;
const LEAVES: u64 = 1800;
const GIVEN_BACK: f64 = 1.0 / 3.0;

pub fn largest_within_an_hour(minutes: &Minutes, hours: Hours, way: Way) -> f64 {
    let closes: Vec<(u64, f64)> = minutes.within(hours.open, hours.close).collect();
    let mut largest = 0.0_f64;
    for (at, (second, price)) in closes.iter().enumerate() {
        let before = closes[..at]
            .iter()
            .rev()
            .take_while(|(earlier, _)| earlier + HOUR >= *second);
        for (_, from) in before {
            largest = largest.max(way.gone(*from, *price));
        }
    }
    largest
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FastMove {
    pub began: u64,
    pub first_fast: u64,
    pub furthest: u64,
}

type Close = (u64, f64);

fn began(closes: &[Close], at: usize, way: Way) -> Option<Close> {
    let (second, price) = *closes.get(at)?;
    let before = closes[..at]
        .iter()
        .rev()
        .take_while(|(earlier, _)| earlier + HOUR >= second);
    let from = before.reduce(|best, close| match way.gone(close.1, best.1) > 0.0 {
        true => close,
        false => best,
    })?;
    (way.gone(from.1, price) >= FAST).then_some(*from)
}

fn furthest<'a>(closes: impl Iterator<Item = &'a Close>, way: Way) -> Option<Close> {
    let furthest = closes.reduce(|best, close| match way.gone(best.1, close.1) > 0.0 {
        true => close,
        false => best,
    });
    furthest.copied()
}

pub fn fast_move(minutes: &Minutes, hours: Hours, way: Way) -> Option<FastMove> {
    let closes: Vec<Close> = minutes.within(hours.open, hours.close).collect();
    let (first_fast, began) = (0..closes.len())
        .find_map(|at| began(&closes, at, way).map(|from| (closes[at].0, from.0)))?;
    let earliest = began.max(hours.open + FIRST_START);
    let latest = hours.close.saturating_sub(LEAVES);
    let judged = closes
        .iter()
        .filter(|(second, _)| (earliest..=latest).contains(second));
    let furthest = furthest(judged, way)?;
    (first_fast <= latest).then_some(FastMove {
        began,
        first_fast,
        furthest: furthest.0,
    })
}

fn is_over(one: &[Close], from: Close, way: Way) -> bool {
    let ends = one.first().zip(furthest(one.iter(), way));
    ends.is_some_and(|(began, furthest)| {
        let (went, back) = (way.gone(began.1, furthest.1), way.gone(from.1, furthest.1));
        went > 0.0 && back >= GIVEN_BACK * went
    })
}

pub fn last_fast_move(minutes: &Minutes, hours: Hours, way: Way) -> Option<u64> {
    let closes: Vec<Close> = minutes.within(hours.open, hours.close).collect();
    let mut last: Option<usize> = None;
    for at in 0..closes.len() {
        let Some(from) = began(&closes, at, way) else {
            continue;
        };
        let place = closes.partition_point(|(second, _)| *second < from.0);
        let is_new = last.is_none_or(|since| is_over(&closes[since..place.max(since)], from, way));
        if is_new {
            last = Some(place);
        }
    }
    last.map(|since| closes[since].0)
}

pub fn largest_in_the_next_hour(minutes: &Minutes, start: u64, way: Way) -> Option<f64> {
    let from = minutes.at(start)?;
    let ahead = minutes.within(start, start + HOUR);
    ahead
        .map(|(_, price)| way.gone(from, price))
        .reduce(f64::max)
        .map(|gone| gone.max(0.0))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/fast.rs"]
mod tests;
