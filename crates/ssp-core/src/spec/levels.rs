use super::document::{Action, CheckOn, LegLevel, LockAndTrail, Momentum, TrailStep, Trailing};
use super::values::Percent;
use crate::results::fills::Side;
use crate::sim::quote::Quote;

pub const ONE: i128 = 1_000_000_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Bound {
    Stop,
    Target,
}

pub fn action_of(side: Side) -> Action {
    match side {
        Side::Buy => Action::Buy,
        Side::Sell => Action::Sell,
    }
}

pub fn side_of(action: Action) -> Side {
    match action {
        Action::Buy => Side::Buy,
        Action::Sell => Side::Sell,
    }
}

pub fn watched(quote: &Quote, check_on: CheckOn, action: Action) -> Option<i64> {
    match (check_on, action) {
        (CheckOn::Ltp | CheckOn::CandleClose { .. }, _) => quote.ltp.filter(|_| !quote.untraded()),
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

fn rises_to(bound: Bound, action: Action) -> bool {
    matches!(
        (bound, action),
        (Bound::Stop, Action::Sell) | (Bound::Target, Action::Buy)
    )
}

pub fn scaled_level(level: &LegLevel, bound: Bound, action: Action, entry: i64) -> Option<i128> {
    let up = rises_to(bound, action);
    let entry = i128::from(entry);
    let signed = |amount: i128| if up { amount } else { -amount };
    match level {
        LegLevel::Pct { value } => value
            .literal()
            .map(|Percent(ppb)| entry * (ONE + signed(i128::from(ppb)))),
        LegLevel::Points { value_paise } => value_paise
            .literal()
            .map(|points| (entry + signed(i128::from(points))) * ONE),
        LegLevel::Premium { level_paise } => {
            level_paise.literal().map(|level| i128::from(level) * ONE)
        }
        LegLevel::ExprAtEntry { .. } | LegLevel::Underlying { .. } | LegLevel::Delta { .. } => None,
    }
}

pub fn spot_action(bullish: bool) -> Action {
    match bullish {
        true => Action::Buy,
        false => Action::Sell,
    }
}

pub fn bullish(put: bool, action: Action) -> bool {
    (action == Action::Buy) != put
}

pub fn underlying_level(level: &LegLevel, bound: Bound, bullish: bool, spot: i64) -> Option<i128> {
    let LegLevel::Underlying { value_paise } = level else {
        return None;
    };
    let points = LegLevel::Points {
        value_paise: value_paise.clone(),
    };
    scaled_level(&points, bound, spot_action(bullish), spot)
}

pub fn delta_reached(level: &LegLevel, bound: Bound, action: Action, delta: f64) -> bool {
    let LegLevel::Delta { value } = level else {
        return false;
    };
    let Some(ratio) = value.literal() else {
        return false;
    };
    let (delta, level) = (delta.abs(), ratio.value());
    match rises_to(bound, action) {
        true => delta >= level,
        false => delta <= level,
    }
}

pub fn reached(level: i128, bound: Bound, action: Action, price: i64) -> bool {
    let price = i128::from(price) * ONE;
    if rises_to(bound, action) {
        price >= level
    } else {
        price <= level
    }
}

pub fn breached(level: &LegLevel, bound: Bound, action: Action, entry: i64, price: i64) -> bool {
    scaled_level(level, bound, action, entry)
        .is_some_and(|level| reached(level, bound, action, price))
}

pub fn favourable(action: Action, entry: i64, price: i64) -> i64 {
    match action {
        Action::Sell => entry - price,
        Action::Buy => price - entry,
    }
}

fn step_size(step: &TrailStep, entry: i64) -> Option<i128> {
    match step {
        TrailStep::Pct { value } => value
            .literal()
            .map(|Percent(ppb)| i128::from(entry) * i128::from(ppb)),
        TrailStep::Points { value_paise } | TrailStep::Underlying { value_paise } => {
            value_paise.literal().map(|points| i128::from(points) * ONE)
        }
    }
}

fn in_favour(action: Action, level: i128, by: i128) -> i128 {
    match action {
        Action::Sell => level - by,
        Action::Buy => level + by,
    }
}

pub fn tighter(action: Action, one: i128, other: i128) -> i128 {
    match action {
        Action::Sell => one.min(other),
        Action::Buy => one.max(other),
    }
}

pub fn entry_level(entry: i64) -> i128 {
    i128::from(entry) * ONE
}

pub fn trailed(
    trailing: &Trailing,
    action: Action,
    entry: i64,
    initial: i128,
    best: i64,
) -> Option<i128> {
    let x = step_size(&trailing.x, entry).filter(|x| *x > 0)?;
    let y = step_size(&trailing.y, entry)?;
    let steps = i128::from(best) * ONE / x;
    Some(in_favour(action, initial, steps * y))
}

pub fn locked(lock: &LockAndTrail, action: Action, entry: i64, best: i64) -> Option<i128> {
    let at = lock.lock_at_paise.literal()?;
    let every = lock
        .trail_every_paise
        .literal()
        .filter(|every| *every > 0)?;
    if best < at {
        return None;
    }
    let steps = i128::from((best - at) / every);
    let by = i128::from(lock.trail_by_paise.literal()?);
    let kept = i128::from(lock.lock_profit_paise.literal()?) + steps * by;
    Some(in_favour(action, entry_level(entry), kept * ONE))
}

pub fn moved_by(up: bool, noted: i64, price: i64, points: i64) -> bool {
    points_reached(up, price, noted, points)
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
