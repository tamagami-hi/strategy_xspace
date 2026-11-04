use super::document::{Action, CheckOn, LegLevel, Momentum};
use super::values::Percent;
use crate::sim::quote::Quote;

const ONE: i128 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    Stop,
    Target,
}

pub fn watched(quote: &Quote, check_on: CheckOn, action: Action) -> Option<i64> {
    match (check_on, action) {
        (CheckOn::Ltp | CheckOn::CandleClose { .. }, _) => quote.ltp,
        (CheckOn::Touch, Action::Sell) => quote.ask,
        (CheckOn::Touch, Action::Buy) => quote.bid,
    }
}

fn scaled_reached(up: bool, price: i64, from: i64, ppb: i64) -> bool {
    let price = i128::from(price) * ONE;
    let from = i128::from(from);
    if up {
        price >= from * (ONE + i128::from(ppb))
    } else {
        price <= from * (ONE - i128::from(ppb))
    }
}

fn points_reached(up: bool, price: i64, from: i64, points: i64) -> bool {
    let (price, from, points) = (i128::from(price), i128::from(from), i128::from(points));
    if up {
        price >= from + points
    } else {
        price <= from - points
    }
}

pub fn breached(level: &LegLevel, bound: Bound, action: Action, entry: i64, price: i64) -> bool {
    let up = matches!(
        (bound, action),
        (Bound::Stop, Action::Sell) | (Bound::Target, Action::Buy)
    );
    match level {
        LegLevel::Pct { value } => value
            .literal()
            .is_some_and(|Percent(ppb)| scaled_reached(up, price, entry, ppb)),
        LegLevel::Points { value_paise } => value_paise
            .literal()
            .is_some_and(|points| points_reached(up, price, entry, points)),
    }
}

pub fn moved(momentum: &Momentum, noted: i64, price: i64) -> bool {
    match momentum {
        Momentum::PctUp { value } => value
            .literal()
            .is_some_and(|Percent(ppb)| scaled_reached(true, price, noted, ppb)),
        Momentum::PctDown { value } => value
            .literal()
            .is_some_and(|Percent(ppb)| scaled_reached(false, price, noted, ppb)),
        Momentum::PointsUp { value } => value
            .literal()
            .is_some_and(|points| points_reached(true, price, noted, points)),
        Momentum::PointsDown { value } => value
            .literal()
            .is_some_and(|points| points_reached(false, price, noted, points)),
    }
}

pub fn came_back(action: Action, price: i64, first_fill: i64) -> bool {
    match action {
        Action::Sell => price <= first_fill,
        Action::Buy => price >= first_fill,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/levels.rs"]
mod tests;
