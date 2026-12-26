use crate::whatif::form::Way;
use crate::whatif::judge::FIRST_START;
use crate::whatif::spot::{Hours, Minutes};

pub const FAST: f64 = 0.0075;
pub const FASTER: f64 = 0.01;
const HOUR: u64 = 3600;
const LEAVES: u64 = 1800;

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

pub fn fast_move(minutes: &Minutes, hours: Hours, way: Way) -> Option<FastMove> {
    let closes: Vec<(u64, f64)> = minutes.within(hours.open, hours.close).collect();
    let (first_fast, began) = closes
        .iter()
        .enumerate()
        .find_map(|(at, (second, price))| {
            let before = closes[..at]
                .iter()
                .rev()
                .take_while(|(earlier, _)| earlier + HOUR >= *second);
            let from = before.reduce(|best, close| match way.gone(close.1, best.1) > 0.0 {
                true => close,
                false => best,
            })?;
            (way.gone(from.1, *price) >= FAST).then_some((*second, from.0))
        })?;
    let earliest = began.max(hours.open + FIRST_START);
    let latest = hours.close.saturating_sub(LEAVES);
    let furthest = closes
        .iter()
        .filter(|(second, _)| (earliest..=latest).contains(second))
        .reduce(|best, close| match way.gone(best.1, close.1) > 0.0 {
            true => close,
            false => best,
        })?;
    (first_fast <= latest).then_some(FastMove {
        began,
        first_fast,
        furthest: furthest.0,
    })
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
