use super::day::{DayTotals, Mark};
use super::intent::{Intent, evaluate};
use super::order::{Context, Order, Pending, Refusal, decision_prices};
use super::quote::Quotes;
use super::record::{Filled, Position, fill_row, trade_row};
use super::seen::Unseen;
use crate::costs::charges::Charged;
use crate::costs::day::DayCharges;
use crate::results::events::Event;
use crate::results::fills::{Fill, FillReason};
use crate::results::trades::Trade;
use crate::tables::InstrumentKind;
use serde_json::json;

#[derive(Debug)]
pub struct Sim<'a> {
    pub(super) context: Context<'a>,
    pub(super) underlying: String,
    pub(super) pending: Vec<Pending>,
    pub(super) open: Vec<Position>,
    pub(super) fills: Vec<Fill>,
    pub(super) trades: Vec<Trade>,
    pub(super) events: Vec<Event>,
    pub(super) charges: DayCharges,
    pub(super) totals: DayTotals,
    pub(super) realised: Option<i64>,
    pub(super) day_base: Option<i64>,
    pub(super) next_fill: u32,
    pub(super) next_trade: u32,
    pub(super) unseen: Vec<Unseen>,
}

impl<'a> Sim<'a> {
    pub fn new(context: Context<'a>, underlying: &str, first_fill: u32, first_trade: u32) -> Self {
        Self {
            context,
            underlying: underlying.to_string(),
            pending: Vec::new(),
            open: Vec::new(),
            fills: Vec::new(),
            trades: Vec::new(),
            events: Vec::new(),
            charges: DayCharges::default(),
            totals: DayTotals::start(),
            realised: Some(0),
            day_base: Some(0),
            next_fill: first_fill,
            next_trade: first_trade,
            unseen: Vec::new(),
        }
    }

    pub fn is_open(&self, leg: u16) -> bool {
        self.open.iter().any(|position| position.leg == leg) && !self.has_pending(leg)
    }

    pub fn has_pending(&self, leg: u16) -> bool {
        self.pending.iter().any(|pending| pending.order.leg == leg)
    }

    pub fn is_closing(&self, leg: u16) -> bool {
        let latency = self.context.model.latency();
        let fills_by = self.context.close_second.saturating_sub(latency);
        let closing = |p: &Pending| p.order.leg == leg && !p.opens && p.ready() < fills_by;
        self.pending.iter().any(closing)
    }

    pub fn next_fill_id(&self) -> u32 {
        self.next_fill
    }

    pub fn next_trade_id(&self) -> u32 {
        self.next_trade
    }

    pub fn position(&self, leg: u16) -> Option<&Position> {
        self.open.iter().find(|position| position.leg == leg)
    }

    pub fn fill_count(&self) -> usize {
        self.fills.len()
    }

    pub fn positions(&self) -> &[Position] {
        &self.open
    }

    pub fn fills(&self) -> &[Fill] {
        &self.fills
    }

    pub fn closed(&self) -> &[Trade] {
        &self.trades
    }

    pub fn events(&self) -> &[Event] {
        &self.events
    }

    pub fn realised(&self) -> Option<i64> {
        self.realised
    }

    pub fn charges_paise(&self) -> Option<i64> {
        self.charges.total_paise()
    }

    pub fn spread_slippage(&self) -> Option<i64> {
        self.totals.spread_slippage
    }

    pub fn decide(&mut self, quotes: &impl Quotes, now: u64, order: Order) -> Result<(), Refusal> {
        self.place(quotes, now, order, Intent::Market)
    }

    pub fn place(
        &mut self,
        quotes: &impl Quotes,
        now: u64,
        order: Order,
        intent: Intent,
    ) -> Result<(), Refusal> {
        let expired = order.instrument.expiry().is_some_and(|expiry| {
            expiry < self.context.date
                || (expiry == self.context.date && now >= self.context.close_second)
        });
        let refused = if expired {
            Some(Refusal::Settled)
        } else if now >= self.context.close_second {
            Some(Refusal::Closed)
        } else {
            None
        };
        if let Some(reason) = refused {
            self.event(
                now,
                "order_refused",
                Some(&order),
                json!({ "reason": reason.name() }),
            );
            return Err(reason);
        }
        if self.has_pending(order.leg) {
            return Err(Refusal::Pending);
        }
        let opens = match self.position(order.leg) {
            None => true,
            Some(position) if position.side == order.side => return Err(Refusal::WrongSide),
            Some(position) if position.quantity != order.quantity() => {
                return Err(Refusal::WrongQuantity);
            }
            Some(_) => false,
        };
        let quote = quotes.at(&order.instrument, now);
        let mut waiting = Pending {
            order: order.clone(),
            decided: now,
            decision: decision_prices(quote),
            opens,
            priced: None,
            intent,
            triggered: None,
            seen_waits: quote.is_some_and(|quote| quote.untraded()),
            last_touch: None,
        };
        let model = self.context.model;
        if model.latency() == 0 {
            waiting.priced = evaluate(model, &mut waiting, quote, now);
        }
        if opens && self.totals.first_entry_ts.is_none() {
            self.totals.first_entry_ts = Some((now * 1000) as i64);
        }
        let mut detail = json!({
            "side": format!("{:?}", order.side).to_lowercase(),
            "quantity": order.quantity(),
            "reason": order.reason.name(),
        });
        match intent {
            Intent::Market => {}
            Intent::Limit { price_paise } => detail["limit_paise"] = json!(price_paise),
            Intent::StopMarket { trigger_paise, .. } => {
                detail["trigger_paise"] = json!(trigger_paise)
            }
        }
        self.event(now, "order", Some(&order), detail);
        self.pending.push(waiting);
        Ok(())
    }

    pub fn exit(
        &mut self,
        quotes: &impl Quotes,
        now: u64,
        leg: u16,
        reason: FillReason,
    ) -> Result<(), Refusal> {
        let position = self.position(leg).ok_or(Refusal::NotOpen)?;
        let order = Order {
            leg,
            instrument: position.instrument.clone(),
            side: position.side.opposite(),
            lots: position.lots,
            lot: position.lot,
            reason,
            re_entry_count: position.re_entry_count,
            vix: position.vix_entry,
        };
        self.decide(quotes, now, order)
    }

    pub fn square_off(&mut self, quotes: &impl Quotes, now: u64, reason: FillReason) -> usize {
        let legs: Vec<u16> = self
            .open
            .iter()
            .map(|position| position.leg)
            .filter(|leg| !self.has_pending(*leg))
            .collect();
        legs.into_iter()
            .filter(|leg| self.exit(quotes, now, *leg, reason).is_ok())
            .count()
    }

    pub fn fill_pending(&mut self, quotes: &impl Quotes, now: u64) {
        if now >= self.context.close_second {
            return;
        }
        self.see_first_trades(quotes, now);
        let model = self.context.model;
        let pending = std::mem::take(&mut self.pending);
        for mut waiting in pending {
            let quote = (waiting.decided < now)
                .then(|| quotes.at(&waiting.order.instrument, now))
                .flatten();
            waiting.see(quote);
            if let Some(priced) = waiting.priced {
                self.filled(waiting, priced);
                continue;
            }
            match evaluate(model, &mut waiting, quote, now) {
                Some(filled) => self.filled(waiting, filled),
                None => self.pending.push(waiting),
            }
        }
    }

    pub fn mark(&mut self, quotes: &impl Quotes, now: u64) -> Mark {
        let mut unrealised = Some(0i64);
        for position in &mut self.open {
            if let Some(ltp) = quotes
                .latest(&position.instrument)
                .and_then(|quote| Some((quote.second, quote.ltp?)))
            {
                position.last_ltp = Some(ltp);
            }
            let pnl = position.last_ltp.and_then(|(_, ltp)| position.pnl_at(ltp));
            if let Some(pnl) = pnl {
                position.mae = position.mae.min(pnl);
                position.mfe = position.mfe.max(pnl);
            }
            unrealised = unrealised
                .zip(pnl)
                .and_then(|(sum, pnl)| sum.checked_add(pnl));
        }
        if let Some(open) = self.realised.zip(unrealised).zip(self.day_base).and_then(
            |((realised, unrealised), base)| realised.checked_add(unrealised)?.checked_sub(base),
        ) {
            let ts = Some((now * 1000) as i64);
            if open > self.totals.max_open_profit {
                (self.totals.max_open_profit, self.totals.max_profit_ts) = (open, ts);
            }
            if open < self.totals.max_open_loss {
                (self.totals.max_open_loss, self.totals.max_loss_ts) = (open, ts);
            }
        }
        Mark {
            realised: self.realised,
            unrealised,
            open_positions: self.open.len() as i16,
        }
    }

    pub(super) fn filled(&mut self, mut waiting: Pending, filled: Filled) {
        if self.closes_on_entry_day(&waiting, filled) {
            waiting.order.instrument = waiting.order.instrument.intraday();
        }
        let kind = waiting.order.instrument.kind();
        let (fill, charged) = fill_row(&self.context, &waiting, filled, self.next_fill);
        self.next_fill += 1;
        if !waiting.opens || kind != InstrumentKind::EquityDelivery {
            self.book_charge(kind, charged.as_ref(), "unfilled_at_close");
        }
        if waiting.seen_waits {
            self.unseen.push(Unseen {
                fill_id: fill.fill_id,
                leg: waiting.order.leg,
                instrument: waiting.order.instrument.clone(),
                entry_part: self
                    .position(waiting.order.leg)
                    .filter(|_| !waiting.opens)
                    .and_then(|position| position.entry.spread_slippage),
            });
        } else {
            self.add_slippage(fill.spread_slippage);
        }
        if waiting.opens {
            self.open.push(Position {
                leg: waiting.order.leg,
                instrument: waiting.order.instrument.clone(),
                side: waiting.order.side,
                lots: waiting.order.lots,
                lot: waiting.order.lot,
                quantity: waiting.order.quantity(),
                entry: fill.clone(),
                re_entry_count: waiting.order.re_entry_count,
                vix_entry: waiting.order.vix,
                last_ltp: None,
                mae: 0,
                mfe: 0,
            });
        } else if let Some(index) = self
            .open
            .iter()
            .position(|position| position.leg == waiting.order.leg)
        {
            self.book_entry(index, kind);
            let position = self.open.remove(index);
            let trade = trade_row(
                &self.underlying,
                &position,
                Some(&fill),
                waiting.order.reason,
                self.next_trade,
            );
            self.next_trade += 1;
            self.book_trade(trade);
        }
        self.fills.push(fill);
    }

    pub(super) fn book_charge(
        &mut self,
        kind: InstrumentKind,
        charged: Option<&Charged>,
        unknown: &'static str,
    ) {
        if let Some(charged) = charged {
            self.charges.add(self.context.exchange, kind, charged);
            self.totals
                .unknown_charges
                .extend(charged.unknown.iter().copied());
            self.totals.unverified_rates |= charged.unverified;
            self.totals.charge_rows.extend(charged.rows.iter().copied());
            self.totals.brokerage_rows.extend(charged.brokerage_row);
        } else {
            self.charges.add_unknown(self.context.exchange, kind);
            self.totals.unknown_charges.insert(unknown);
        }
    }

    pub(super) fn book_trade(&mut self, trade: Trade) {
        self.totals.trades += 1;
        self.totals.gross_pnl = self
            .totals
            .gross_pnl
            .zip(trade.gross_pnl)
            .and_then(|(sum, part)| sum.checked_add(part));
        self.realised = self
            .realised
            .zip(trade.gross_pnl)
            .and_then(|(sum, part)| sum.checked_add(part));
        self.trades.push(trade);
    }

    pub(super) fn event(
        &mut self,
        second: u64,
        kind: &str,
        order: Option<&Order>,
        detail: serde_json::Value,
    ) {
        self.events.push(Event {
            ts: (second * 1000) as i64,
            date: self.context.date,
            kind: kind.to_string(),
            leg: order.map(|order| order.leg),
            security_id: order.map(|order| order.instrument.security_id),
            detail: detail.to_string(),
        });
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/book.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/held.rs"]
mod held_tests;
