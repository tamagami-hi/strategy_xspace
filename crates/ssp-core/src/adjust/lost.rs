use crate::results::fills::FillReason;
use crate::results::trades::Trade;
use std::collections::BTreeSet;
use time::Date;

pub(super) fn lost_dates(trades: &[Trade], intraday: bool) -> BTreeSet<Date> {
    trades
        .iter()
        .filter(|trade| intraday && trade.exit_price.is_none())
        .filter(|trade| trade.exit_reason != FillReason::Expiry)
        .map(|trade| trade.entry_date)
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/adjust/lost.rs"]
mod tests;
