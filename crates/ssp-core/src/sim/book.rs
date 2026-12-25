use super::between::Between;
use super::cycle::{Cycle, CycleToday};
use super::day::DayTotals;
use super::fill::Model;
use super::intent::{Intent, evaluate};
use super::order::{Context, Order, Pending, Refusal, decision_prices};
use super::quote::{Quote, Quotes, TOUCH_CROSSED};
use super::record::Position;
use super::seen::Unseen;
use crate::candles::path::held_by;
use crate::costs::day::DayCharges;
use crate::costs::freeze::Slicing;
use crate::costs::ticks::{SaleFloor, SaleTicks};
use crate::results::entry_iv::EntryIv;
use crate::results::events::Event;
use crate::results::fills::{Fill, FillReason};
use crate::results::floors::FillFloor;
use crate::results::trades::Trade;
use crate::spec::stale::DECISION_FRAME_MAX_AGE;
use serde_json::json;
use std::collections::BTreeMap;

static NO_TICKS: SaleTicks = SaleTicks::EMPTY;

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
    pub(super) cycle: Cycle,
    pub(super) today: CycleToday,
    pub(super) next_fill: u32,
    pub(super) next_trade: u32,
    pub(super) unseen: Vec<Unseen>,
    pub(super) between: Option<Between>,
    pub(super) ticks: Option<&'a SaleTicks>,
    pub(super) floors: BTreeMap<u32, FillFloor>,
    pub(super) entry_ivs: Vec<EntryIv>,
    pub(super) stepped_to: u64,
    pub(super) last_step: u64,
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
            cycle: Cycle::starting(first_fill, Some(0)),
            today: CycleToday::default(),
            next_fill: first_fill,
            next_trade: first_trade,
            unseen: Vec::new(),
            between: None,
            ticks: None,
            floors: BTreeMap::new(),
            entry_ivs: Vec::new(),
            stepped_to: 0,
            last_step: context.close_second.saturating_sub(DECISION_FRAME_MAX_AGE),
        }
    }

    pub fn with_step(self, step_seconds: u64) -> Self {
        let last_step = self.context.close_second.saturating_sub(step_seconds);
        Self { last_step, ..self }
    }

    pub fn with_ticks(self, ticks: Option<&'a SaleTicks>) -> Self {
        Self { ticks, ..self }
    }

    pub fn note_entry_iv(&mut self, entry: EntryIv) {
        self.entry_ivs.push(entry);
    }

    fn floor_of(&self, quotes: &impl Quotes, now: u64, order: &Order) -> Option<SaleFloor> {
        let context = &self.context;
        let ticks = self.ticks.unwrap_or(&NO_TICKS);
        let price = || ticks.price_of(context.date, now, quotes.spot(now));
        ticks.floor(context.date, &order.instrument, context.exchange, price)
    }

    pub fn is_open(&self, leg: u16) -> bool {
        self.open.iter().any(|position| position.leg == leg) && !self.has_pending(leg)
    }

    pub fn has_pending(&self, leg: u16) -> bool {
        self.pending.iter().any(|pending| pending.order.leg == leg)
    }

    pub fn is_closing(&self, leg: u16) -> bool {
        let (model, close) = (self.context.model, self.context.close_second);
        let fills_by = |p: &Pending| close.saturating_sub(p.latency(model));
        let closing = |p: &Pending| p.order.leg == leg && !p.opens && p.ready() < fills_by(p);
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

    pub fn ticks(&self) -> &BTreeMap<u32, FillFloor> {
        &self.floors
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

    pub fn brokerage_floor(&self) -> bool {
        self.totals.brokerage_orders.values().any(Slicing::is_floor)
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
        let held = held_by(order.side);
        let quote = quotes.held_at(&order.instrument, now, held);
        let ticked = self.floor_of(quotes, now, &order);
        let on_candles = matches!(self.context.model, Model::Candle { .. });
        let tick_paise = ticked
            .filter(|_| on_candles)
            .map(|ticked| ticked.tick_paise);
        let crossing = match opens {
            true => order.side,
            false => held,
        };
        let moved = self.between.and_then(|at| {
            let to = quotes.held_at(&order.instrument, now, crossing);
            Some((at, at.quote(quotes, (&order.instrument, crossing), to)?))
        });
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
            due: None,
            crossed: moved.is_some(),
            tick: ticked,
            tick_paise,
            met_crossed_touch: false,
        };
        let model = self.context.model;
        let mut crossed = None;
        if waiting.latency(model) == 0 {
            crossed = moved.map(|(at, _)| at);
            let at = moved.map_or(quote, |(_, moved)| Some(moved));
            waiting.priced = evaluate(model, &mut waiting, at, now);
            if waiting.priced.is_none() {
                self.note_crossed(&mut waiting, at, now);
            }
        }
        if opens && self.totals.first_entry_ts.is_none() {
            self.totals.first_entry_ts = Some((now * 1000) as i64);
        }
        let mut detail = json!({
            "side": format!("{:?}", order.side).to_lowercase(),
            "quantity": order.quantity(),
            "reason": order.reason.name(),
        });
        if let Some(at) = crossed.filter(|_| waiting.priced.is_some()) {
            detail["between"] = json!({ "from_ms": at.from * 1000, "fraction": at.fraction });
        }
        match intent {
            Intent::Market => {}
            Intent::Limit { price_paise } => detail["limit_paise"] = json!(price_paise),
            Intent::StopMarket { trigger_paise, .. } => {
                detail["trigger_paise"] = json!(trigger_paise)
            }
        }
        self.event(now, "order", Some(&order), detail);
        if waiting.priced.is_some() {
            self.note_together(quotes, now, &order);
        }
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

    pub fn fill_between(&mut self, between: Option<Between>) {
        self.between = between;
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

    pub fn has_pending_exit(&self) -> bool {
        self.pending.iter().any(|pending| !pending.opens)
    }

    pub fn fill_pending(&mut self, quotes: &impl Quotes, now: u64) {
        self.fill_where(quotes, now, false);
    }

    pub fn fill_exits(&mut self, quotes: &impl Quotes, now: u64) {
        self.fill_where(quotes, now, true);
    }

    fn fill_where(&mut self, quotes: &impl Quotes, now: u64, exits_only: bool) {
        if now >= self.context.close_second {
            return;
        }
        self.stepped_to = self.stepped_to.max(now);
        self.see_first_trades(quotes, now);
        let model = self.context.model;
        let pending = std::mem::take(&mut self.pending);
        for mut waiting in pending {
            if exits_only && waiting.opens {
                self.pending.push(waiting);
                continue;
            }
            let quote = (waiting.decided < now)
                .then(|| quotes.held_at(&waiting.order.instrument, now, waiting.held()))
                .flatten();
            waiting.see(quote);
            if let Some(priced) = waiting.priced {
                self.filled(waiting, priced);
                continue;
            }
            match evaluate(model, &mut waiting, quote, now) {
                Some(filled) => {
                    self.note_together(quotes, now, &waiting.order);
                    self.filled(waiting, filled)
                }
                None => {
                    self.note_crossed(&mut waiting, quote, now);
                    self.pending.push(waiting);
                }
            }
        }
    }

    fn note_crossed(&mut self, waiting: &mut Pending, quote: Option<Quote>, now: u64) {
        let Some(quote) = quote.filter(Quote::crossed) else {
            return;
        };
        let due = now >= self.context.model.due(waiting);
        if waiting.met_crossed_touch || !due || !matches!(self.context.model, Model::Touch { .. }) {
            return;
        }
        waiting.met_crossed_touch = true;
        let detail = json!({ "bid_paise": quote.bid, "ask_paise": quote.ask, "second": now });
        self.event(now, TOUCH_CROSSED, Some(&waiting.order), detail);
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
            key: order.map(|order| order.instrument.key),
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

#[cfg(test)]
#[path = "../../../../tests/unit/core/sim/crossed.rs"]
mod crossed_tests;
