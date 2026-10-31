use super::day::{Day, DayTotals, Mark};
use super::fill::Model;
use super::order::{Context, Order, Pending, Refusal, decision_prices, decision_touch};
use super::quote::Quotes;
use super::record::{Filled, Position, fill_row, trade_row};
use crate::costs::day::DayCharges;
use crate::results::events::Event;
use crate::results::fills::{Fill, FillReason};
use crate::results::trades::Trade;
use crate::tables::InstrumentKind;
use serde_json::json;

#[derive(Debug)]
pub struct Sim<'a> {
    context: Context<'a>,
    underlying: String,
    pending: Vec<Pending>,
    open: Vec<Position>,
    fills: Vec<Fill>,
    trades: Vec<Trade>,
    events: Vec<Event>,
    charges: DayCharges,
    totals: DayTotals,
    realised: Option<i64>,
    next_fill: u32,
    next_trade: u32,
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
            next_fill: first_fill,
            next_trade: first_trade,
        }
    }

    pub fn is_open(&self, leg: u16) -> bool {
        self.open.iter().any(|position| position.leg == leg) && !self.has_pending(leg)
    }

    pub fn has_pending(&self, leg: u16) -> bool {
        self.pending.iter().any(|pending| pending.order.leg == leg)
    }

    pub fn position(&self, leg: u16) -> Option<&Position> {
        self.open.iter().find(|position| position.leg == leg)
    }

    pub fn fill_count(&self) -> usize {
        self.fills.len()
    }

    pub fn decide(&mut self, quotes: &impl Quotes, now: u64, order: Order) -> Result<(), Refusal> {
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
        let decision = decision_prices(quote);
        let model = self.context.model;
        let priced = quote
            .filter(|_| model.latency() == 0)
            .and_then(|quote| model.price(&quote, order.side))
            .map(|(price, displayed)| Filled {
                second: now,
                price,
                displayed,
                at_decision_touch: false,
                unfilled_at_close: false,
            });
        if opens && self.totals.first_entry_ts.is_none() {
            self.totals.first_entry_ts = Some((now * 1000) as i64);
        }
        self.event(
            now,
            "order",
            Some(&order),
            json!({
                "side": format!("{:?}", order.side).to_lowercase(),
                "quantity": order.quantity(),
                "reason": order.reason.name(),
            }),
        );
        self.pending.push(Pending {
            order,
            decided: now,
            decision,
            opens,
            priced,
        });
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
            instrument: position.instrument,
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
        let model = self.context.model;
        let pending = std::mem::take(&mut self.pending);
        for waiting in pending {
            if let Some(priced) = waiting.priced {
                self.filled(waiting, priced);
                continue;
            }
            let price = (waiting.decided < now)
                .then(|| quotes.at(&waiting.order.instrument, now))
                .flatten()
                .and_then(|quote| model.price(&quote, waiting.order.side));
            match price {
                Some((price, displayed)) => self.filled(
                    waiting,
                    Filled {
                        second: now,
                        price,
                        displayed,
                        at_decision_touch: false,
                        unfilled_at_close: false,
                    },
                ),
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
        if let Some(open) = self
            .realised
            .zip(unrealised)
            .map(|(realised, unrealised)| realised + unrealised)
        {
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

    pub fn close_day(mut self) -> Day {
        let pending = std::mem::take(&mut self.pending);
        for waiting in pending {
            if let Some(priced) = waiting.priced {
                self.filled(waiting, priced);
                continue;
            }
            if waiting.opens {
                self.event(
                    waiting.decided,
                    "entry_unfilled",
                    Some(&waiting.order),
                    json!({}),
                );
                continue;
            }
            let fallback =
                decision_touch(&waiting).filter(|_| self.context.model == Model::NextTouch);
            if let Some(price) = fallback {
                self.event(
                    waiting.decided,
                    "filled_at_decision_touch",
                    Some(&waiting.order),
                    json!({}),
                );
                self.filled(
                    waiting,
                    Filled {
                        second: waiting.decided,
                        price,
                        displayed: None,
                        at_decision_touch: true,
                        unfilled_at_close: false,
                    },
                );
                continue;
            }
            self.unfilled(waiting);
        }
        self.totals.charges = self.charges.total_paise();
        self.totals.net_pnl = self
            .totals
            .gross_pnl
            .zip(self.totals.charges)
            .and_then(|(gross, charges)| gross.checked_sub(charges));
        Day {
            fills: self.fills,
            trades: self.trades,
            events: self.events,
            totals: self.totals,
        }
    }

    fn unfilled(&mut self, waiting: Pending) {
        let valued = self
            .position(waiting.order.leg)
            .and_then(|position| position.last_ltp)
            .filter(|(second, _)| *second >= waiting.decided);
        self.event(
            waiting.decided,
            "unfilled_at_close",
            Some(&waiting.order),
            json!({ "valued": valued.is_some() }),
        );
        match valued {
            Some((second, price)) => self.filled(
                waiting,
                Filled {
                    second,
                    price,
                    displayed: None,
                    at_decision_touch: false,
                    unfilled_at_close: true,
                },
            ),
            None => {
                let Some(index) = self
                    .open
                    .iter()
                    .position(|position| position.leg == waiting.order.leg)
                else {
                    return;
                };
                let position = self.open.remove(index);
                let trade = trade_row(
                    &self.underlying,
                    &position,
                    None,
                    waiting.order.reason,
                    self.next_trade,
                );
                self.next_trade += 1;
                self.book_trade(trade);
            }
        }
    }

    fn filled(&mut self, waiting: Pending, filled: Filled) {
        let (fill, charged) = fill_row(&self.context, &waiting, filled, self.next_fill);
        self.next_fill += 1;
        if let Some(charged) = &charged {
            self.charges
                .add(self.context.exchange, InstrumentKind::IndexOption, charged);
            self.totals
                .unknown_charges
                .extend(charged.unknown.iter().copied());
            self.totals.unverified_rates |= charged.unverified;
            self.totals.charge_rows.extend(charged.rows.iter().copied());
            self.totals.brokerage_rows.extend(charged.brokerage_row);
        } else {
            self.charges
                .add_unknown(self.context.exchange, InstrumentKind::IndexOption);
            self.totals.unknown_charges.insert("unfilled_at_close");
        }
        self.totals.spread_slippage = self
            .totals
            .spread_slippage
            .zip(fill.spread_slippage)
            .and_then(|(sum, part)| sum.checked_add(part));
        if waiting.opens {
            self.open.push(Position {
                leg: waiting.order.leg,
                instrument: waiting.order.instrument,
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

    fn book_trade(&mut self, trade: Trade) {
        self.totals.trades += 1;
        self.totals.gross_pnl = self
            .totals
            .gross_pnl
            .zip(trade.gross_pnl)
            .and_then(|(sum, part)| sum.checked_add(part));
        self.realised = self.totals.gross_pnl;
        self.trades.push(trade);
    }

    fn event(&mut self, second: u64, kind: &str, order: Option<&Order>, detail: serde_json::Value) {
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
