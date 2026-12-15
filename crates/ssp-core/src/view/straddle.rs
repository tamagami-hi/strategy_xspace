use super::atm::atm_of;
use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use crate::archive::chain::day::DayColumns;

const VOLUME: Column = Column::Quantity(QuantityField::Volume);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StraddlePick {
    Atm(i32),
    Strike(i64),
    Cheapest,
}

pub fn straddle_by(day: &DayColumns, frame: usize, pick: StraddlePick) -> Option<i64> {
    let strikes = day.strikes(frame);
    let position = match pick {
        StraddlePick::Atm(offset) => {
            let atm = atm_of(strikes, day.spot(frame)?).ok()?;
            let found = i64::try_from(atm).ok()? + i64::from(offset);
            usize::try_from(found)
                .ok()
                .filter(|position| *position < strikes.len())?
        }
        StraddlePick::Strike(paise) => strikes.binary_search(&paise).ok()?,
        StraddlePick::Cheapest => return cheapest_straddle(day, frame).map(|(_, premium)| premium),
    };
    straddle_at(day, frame, position)
}

pub fn straddle_at(day: &DayColumns, frame: usize, position: usize) -> Option<i64> {
    let traded =
        |side| !day.holds(VOLUME) || day.quantity(frame, side, QuantityField::Volume, position) > 0;
    let leg = |side| {
        day.price(frame, side, PriceField::Ltp, position)
            .filter(|_| traded(side))
    };
    leg(Side::Call)?.checked_add(leg(Side::Put)?)
}

pub fn cheapest_straddle(day: &DayColumns, frame: usize) -> Option<(usize, i64)> {
    (0..day.width(frame))
        .filter_map(|position| Some((position, straddle_at(day, frame, position)?)))
        .min_by_key(|(position, premium)| (*premium, *position))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/view/straddle.rs"]
mod tests;
