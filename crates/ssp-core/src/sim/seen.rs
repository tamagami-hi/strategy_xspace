use super::book::Sim;
use super::order::spread_slippage;
use super::quote::{Instrument, Quotes};
use crate::results::events::Event;
use crate::results::fills::Fill;
use serde_json::json;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unseen {
    pub fill_id: u32,
    pub leg: u16,
    pub instrument: Instrument,
    pub entry_part: Option<i64>,
}

fn part_of(fills: &[Fill], fill_id: u32) -> Option<Option<i64>> {
    fills
        .iter()
        .find(|fill| fill.fill_id == fill_id)
        .map(|fill| fill.spread_slippage)
}

impl Sim<'_> {
    pub(super) fn add_slippage(&mut self, part: Option<i64>) {
        self.totals.spread_slippage = self
            .totals
            .spread_slippage
            .zip(part)
            .and_then(|(sum, part)| sum.checked_add(part));
    }

    pub(super) fn see_first_trades(&mut self, quotes: &impl Quotes, now: u64) {
        let unseen = std::mem::take(&mut self.unseen);
        for waiting in unseen {
            match quotes
                .at(&waiting.instrument, now)
                .and_then(|quote| quote.traded_ltp())
            {
                Some(ltp) => self.seen(&waiting, ltp),
                None => self.unseen.push(waiting),
            }
        }
    }

    fn seen(&mut self, waiting: &Unseen, ltp: i64) {
        let id = waiting.fill_id;
        let Some(fill) = self.fills.iter_mut().find(|fill| fill.fill_id == id) else {
            return;
        };
        fill.decision.ltp = Some(ltp);
        fill.spread_slippage =
            spread_slippage(fill.side, fill.fill_price, Some(ltp), fill.quantity);
        let (decision, part) = (fill.decision, fill.spread_slippage);
        self.add_slippage(part);
        for position in self.open.iter_mut().filter(|p| p.entry.fill_id == id) {
            position.entry.decision = decision;
            position.entry.spread_slippage = part;
        }
        let fills = &self.fills;
        for trade in self
            .trades
            .iter_mut()
            .filter(|trade| trade.entry_fill_id == id || trade.exit_fill_id == Some(id))
        {
            let entry = part_of(fills, trade.entry_fill_id).unwrap_or(waiting.entry_part);
            let exit = trade
                .exit_fill_id
                .and_then(|exit| part_of(fills, exit))
                .flatten();
            trade.spread_slippage = entry
                .zip(exit)
                .and_then(|(entry, exit)| entry.checked_add(exit));
        }
    }

    pub(super) fn unseen_at_close(&mut self) {
        let unseen = std::mem::take(&mut self.unseen);
        for waiting in &unseen {
            self.events.push(Event {
                ts: (self.context.close_second * 1000) as i64,
                date: self.context.date,
                kind: "seen_price_unknown".to_string(),
                leg: Some(waiting.leg),
                security_id: Some(waiting.instrument.security_id),
                detail: json!({ "fill_id": waiting.fill_id }).to_string(),
            });
        }
        if !unseen.is_empty() {
            self.totals.spread_slippage = None;
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/seen.rs"]
mod tests;
