use crate::clock::unix_second;
use crate::metrics::positions::{Books, grouped};
use crate::results::fills::{Fill, FillReason};
use crate::results::lost::LostDays;
use crate::results::trades::Trade;
use crate::results::view::ViewTrade;
use std::collections::{BTreeMap, BTreeSet};
use time::{Date, Time};

const MS_PER_SECOND: i64 = 1_000;

pub(super) fn lost_dates(trades: &[Trade], intraday: bool) -> BTreeSet<Date> {
    trades
        .iter()
        .filter(|trade| intraday && trade.exit_price.is_none())
        .filter(|trade| trade.exit_reason != FillReason::Expiry)
        .map(|trade| trade.entry_date)
        .collect()
}

fn closed_on(trade: &Trade, fills: &BTreeMap<u32, &Fill>, lost: &LostDays) -> Option<Date> {
    if let Some(id) = trade.exit_fill_id {
        return fills.get(&id).map(|fill| fill.date);
    }
    match trade.exit_reason {
        FillReason::Expiry => trade.expiry,
        _ => lost.unpriced_closing(trade.entry_date),
    }
}

pub(super) fn without_lost_positions(
    trades: Vec<ViewTrade>,
    lost: &LostDays,
    fills: &BTreeMap<u32, &Fill>,
    books: &Books,
) -> Vec<ViewTrade> {
    if lost.is_empty() {
        return trades;
    }
    let ends: Vec<Option<Date>> = trades
        .iter()
        .map(|viewed| closed_on(&viewed.trade, fills, lost).filter(|date| lost.contains(*date)))
        .collect();
    let bounded: Vec<ViewTrade> = trades
        .iter()
        .zip(&ends)
        .map(|(viewed, end)| {
            let mut bounded = viewed.clone();
            let last = end.and_then(|date| date.next_day());
            let last = last.map(|next| unix_second(next, Time::MIDNIGHT) as i64 * MS_PER_SECOND);
            bounded.trade.exit_ts = bounded.trade.exit_ts.or(last);
            bounded
        })
        .collect();
    let left_out: BTreeSet<usize> = grouped(&bounded, books)
        .into_iter()
        .filter(|group| group.iter().any(|place| ends[*place].is_some()))
        .flatten()
        .collect();
    let kept = trades.into_iter().enumerate();
    kept.filter(|(place, _)| !left_out.contains(place))
        .map(|(_, viewed)| viewed)
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/lost.rs"]
mod tests;
