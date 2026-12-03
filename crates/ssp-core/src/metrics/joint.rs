use crate::results::fills::Fill;
use crate::results::path::Stretch;
use crate::results::trades::Trade;
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

pub const HELD_OVERNIGHT: &str =
    "the strategy holds overnight, and the run keeps its open P&L by the day, not by the position";
pub const STILL_OPEN: &str = "a leg of the position has no exit";
pub const NO_PATH: &str = "the run's second path does not cover the position's entry and exit";
pub const BOOKS_TOGETHER: &str = "another book held legs at the same time";
pub const UNPRICED_BEFORE: &str = "a trade closed earlier that day has an unknown P&L";

#[derive(Debug, Clone, Copy)]
pub struct RunFiles<'a> {
    pub fills: &'a [Fill],
    pub trades: &'a [Trade],
    pub path: &'a [Stretch],
    pub intraday: bool,
}

impl RunFiles<'_> {
    pub fn none() -> Self {
        Self {
            fills: &[],
            trades: &[],
            path: &[],
            intraday: false,
        }
    }
}

#[derive(Debug, Default)]
struct Day<'a> {
    path: Vec<&'a Stretch>,
    trades: Vec<&'a Trade>,
}

#[derive(Debug)]
pub struct Joined<'a> {
    days: BTreeMap<Date, Day<'a>>,
    intraday: bool,
}

impl<'a> Joined<'a> {
    pub fn of(files: &RunFiles<'a>) -> Self {
        let mut days: BTreeMap<Date, Day<'a>> = BTreeMap::new();
        for stretch in files.path {
            days.entry(stretch.date).or_default().path.push(stretch);
        }
        for trade in files.trades {
            days.entry(trade.entry_date).or_default().trades.push(trade);
        }
        Self {
            days,
            intraday: files.intraday,
        }
    }
}

pub fn joint(legs: &[&Trade], joined: &Joined<'_>) -> Result<(i64, i64), &'static str> {
    if !joined.intraday {
        return Err(HELD_OVERNIGHT);
    }
    let entry = legs
        .iter()
        .map(|trade| trade.entry_ts)
        .min()
        .ok_or(STILL_OPEN)?;
    let exits: Option<Vec<i64>> = legs.iter().map(|trade| trade.exit_ts).collect();
    let exit = exits
        .and_then(|exits| exits.into_iter().max())
        .ok_or(STILL_OPEN)?;
    let found = joined.days.get(&legs[0].entry_date).ok_or(NO_PATH)?;
    let (day, same_day) = (&found.path, &found.trades);
    let opened = same_day.iter().map(|trade| trade.entry_ts).min();
    let first = day.first().ok_or(NO_PATH)?;
    let flat = first.low == first.high && opened.is_some_and(|opened| first.from_ts < opened);
    let starts = |ts: i64| day.iter().any(|stretch| stretch.from_ts == ts);
    if !flat || !starts(entry) || !starts(exit) {
        return Err(NO_PATH);
    }
    let own: BTreeSet<u32> = legs.iter().map(|trade| trade.trade_id).collect();
    let together = same_day.iter().any(|trade| {
        let held_after = trade.exit_ts.is_none_or(|ends| ends > entry);
        !own.contains(&trade.trade_id) && trade.entry_ts < exit && held_after
    });
    if together {
        return Err(BOOKS_TOGETHER);
    }
    let closed = same_day
        .iter()
        .filter(|trade| trade.exit_ts.is_some_and(|ends| ends <= entry))
        .try_fold(0i64, |sum, trade| sum.checked_add(trade.gross_pnl?))
        .ok_or(UNPRICED_BEFORE)?;
    let base = first.last.checked_add(closed).ok_or(UNPRICED_BEFORE)?;
    let inside = day
        .iter()
        .filter(|stretch| entry <= stretch.from_ts && stretch.from_ts < exit);
    let (worst, best) = inside.fold((0i64, 0i64), |(worst, best), stretch| {
        (
            worst.min(stretch.low.saturating_sub(base)),
            best.max(stretch.high.saturating_sub(base)),
        )
    });
    Ok((worst, best))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/joint.rs"]
mod tests;
