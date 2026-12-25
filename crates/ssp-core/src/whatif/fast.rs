use crate::whatif::form::Way;
use crate::whatif::spot::{Hours, Minutes};

pub const FAST: f64 = 0.0075;
pub const FASTER: f64 = 0.01;
const HOUR: u64 = 3600;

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
