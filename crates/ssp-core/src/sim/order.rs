use super::fill::Model;
use super::intent::{Intent, Triggered};
use super::quote::{Instrument, Quote};
use super::record::Filled;
use crate::candles::path::held_by;
use crate::costs::charges::Tables;
use crate::costs::lots::Lot;
use crate::costs::ticks::SaleFloor;
use crate::exchange::Exchange;
use crate::results::fills::{DecisionPrices, FillReason, Side};
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Context<'a> {
    pub date: Date,
    pub exchange: Exchange,
    pub close_second: u64,
    pub tables: Tables<'a>,
    pub model: Model,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Order {
    pub leg: u16,
    pub instrument: Instrument,
    pub side: Side,
    pub lots: i32,
    pub lot: Lot,
    pub reason: FillReason,
    pub re_entry_count: i16,
    pub vix: Option<i64>,
}

impl Order {
    pub fn quantity(&self) -> i64 {
        i64::from(self.lots) * i64::from(self.lot.size)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    Pending,
    NotOpen,
    WrongSide,
    WrongQuantity,
    Settled,
    Closed,
}

impl Refusal {
    pub fn name(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::NotOpen => "not_open",
            Self::WrongSide => "wrong_side",
            Self::WrongQuantity => "wrong_quantity",
            Self::Settled => "settled",
            Self::Closed => "closed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pending {
    pub order: Order,
    pub decided: u64,
    pub decision: DecisionPrices,
    pub opens: bool,
    pub priced: Option<Filled>,
    pub intent: Intent,
    pub triggered: Option<Triggered>,
    pub seen_waits: bool,
    pub last_touch: Option<Filled>,
    pub due: Option<u64>,
    pub crossed: bool,
    pub tick: Option<SaleFloor>,
    pub tick_paise: Option<i64>,
    pub met_crossed_touch: bool,
}

impl Pending {
    pub fn sale_tick(&self) -> Option<SaleFloor> {
        let floored = self.order.side == Side::Sell && self.order.instrument.kind().is_option();
        self.tick.filter(|_| floored)
    }

    pub fn held(&self) -> Side {
        held_by(self.order.side)
    }

    pub fn ready(&self) -> u64 {
        self.triggered
            .map_or(self.decided, |triggered| triggered.second)
    }

    pub fn latency(&self, model: Model) -> u64 {
        if self.crossed {
            return 0;
        }
        model.latency_of(self.opens, self.order.reason)
    }

    pub fn see(&mut self, quote: Option<Quote>) {
        if let Some(ltp) = quote
            .filter(|_| self.seen_waits)
            .and_then(|quote| quote.traded_ltp())
        {
            self.decision.ltp = Some(ltp);
            self.seen_waits = false;
        }
    }
}

pub fn decision_prices(quote: Option<Quote>) -> DecisionPrices {
    DecisionPrices {
        ltp: quote
            .filter(|quote| !quote.untraded())
            .and_then(|quote| quote.ltp),
        bid: quote.and_then(|quote| quote.bid),
        ask: quote.and_then(|quote| quote.ask),
    }
}

pub fn decision_touch(pending: &Pending) -> Option<i64> {
    let decision = pending.decision;
    if matches!((decision.bid, decision.ask), (Some(bid), Some(ask)) if ask < bid) {
        return None;
    }
    match pending.order.side {
        Side::Buy => pending.decision.ask,
        Side::Sell => pending.decision.bid,
    }
}

pub fn spread_slippage(
    side: Side,
    fill: i64,
    reference: Option<i64>,
    quantity: i64,
) -> Option<i64> {
    let against = match side {
        Side::Buy => fill.checked_sub(reference?)?,
        Side::Sell => reference?.checked_sub(fill)?,
    };
    i64::try_from(i128::from(against) * i128::from(quantity)).ok()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/order.rs"]
mod tests;
