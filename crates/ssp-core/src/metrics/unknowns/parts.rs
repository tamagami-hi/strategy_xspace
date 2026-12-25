use super::{EXIT_PRICE, GROSS_PNL, MEASURED_SLIPPAGE};
use crate::adjust::counted::{CountedOn, OWN_DAYS};
use crate::results::daily::DailyRow;
use crate::results::fills::{COMPONENTS, Fill};
use crate::results::trades::Trade;
use crate::results::view::ViewTrade;
use std::collections::BTreeMap;
use time::Date;

pub struct RowParts<'a> {
    by_id: BTreeMap<u32, &'a Fill>,
    by_day: BTreeMap<Date, Vec<&'a Fill>>,
}

fn named(
    fills: &[&Fill],
    first: Option<&'static str>,
    last: Option<&'static str>,
) -> Vec<&'static str> {
    let charged = COMPONENTS
        .iter()
        .enumerate()
        .filter(|(place, _)| {
            fills
                .iter()
                .any(|fill| fill.charges.each()[*place].is_none())
        })
        .map(|(_, name)| *name);
    let unseen = fills
        .iter()
        .any(|fill| fill.spread_slippage.is_none())
        .then_some(MEASURED_SLIPPAGE);
    first
        .into_iter()
        .chain(charged)
        .chain(last)
        .chain(unseen)
        .collect()
}

impl<'a> RowParts<'a> {
    pub fn new(fills: &'a [Fill]) -> Self {
        Self::counted(fills, &OWN_DAYS)
    }

    pub fn counted(fills: &'a [Fill], counted_on: &CountedOn) -> Self {
        let mut by_day: BTreeMap<Date, Vec<&'a Fill>> = BTreeMap::new();
        for fill in fills {
            let date = counted_on.date_of(fill.date);
            by_day.entry(date).or_default().push(fill);
        }
        Self {
            by_id: fills.iter().map(|fill| (fill.fill_id, fill)).collect(),
            by_day,
        }
    }

    pub fn trade(&self, trade: &Trade) -> Vec<&'static str> {
        let fills: Vec<&Fill> = [Some(trade.entry_fill_id), trade.exit_fill_id]
            .into_iter()
            .flatten()
            .filter_map(|id| self.by_id.get(&id).copied())
            .collect();
        let exit = trade.exit_price.is_none().then_some(EXIT_PRICE);
        named(&fills, exit, None)
    }

    pub fn trades(&self, trades: &[ViewTrade]) -> Vec<&'static str> {
        let mut found: Vec<&'static str> = Vec::new();
        for viewed in trades {
            for part in self.trade(&viewed.trade) {
                if !found.contains(&part) {
                    found.push(part);
                }
            }
        }
        found
    }

    pub fn day(&self, day: &DailyRow) -> Vec<&'static str> {
        let fills = self.by_day.get(&day.date).map_or(&[][..], Vec::as_slice);
        let gross = (day.gross_pnl.is_none() && !day.status.is_gap()).then_some(GROSS_PNL);
        named(fills, None, gross)
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/unknowns/parts.rs"]
mod tests;
