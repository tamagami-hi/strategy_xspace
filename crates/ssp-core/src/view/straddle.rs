use crate::archive::chain::columns::{PriceField, Side};
use crate::archive::chain::day::DayColumns;

pub fn straddle_at(day: &DayColumns, frame: usize, position: usize) -> Option<i64> {
    let call = day.price(frame, Side::Call, PriceField::Ltp, position)?;
    call.checked_add(day.price(frame, Side::Put, PriceField::Ltp, position)?)
}

pub fn cheapest_straddle(day: &DayColumns, frame: usize) -> Option<(usize, i64)> {
    (0..day.width(frame))
        .filter_map(|position| Some((position, straddle_at(day, frame, position)?)))
        .min_by_key(|(position, premium)| (*premium, *position))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/view/straddle.rs"]
mod tests;
