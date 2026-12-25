use super::book::Sim;
use super::day::{Day, DayTotals};
use super::fill::Model;
use super::intent::Intent;
use super::order::{Pending, decision_touch};
use super::record::{Filled, trade_row};
use super::settle::SpotProxy;
use crate::clock::unix_second;
use crate::tables::InstrumentKind;
use serde_json::json;
use time::Time;

pub const PRICED_AT_LAST_TRADE: &str = "priced_at_last_trade";

impl Sim<'_> {
    pub fn close_day(mut self) -> Day {
        self.end_session(false);
        self.into_day()
    }

    pub(super) fn end_session(&mut self, carries: bool) {
        let proxy = SpotProxy::missing(self.context.date, self.context.close_second);
        self.settle_expiry(self.context.close_second, &proxy);
        let pending = std::mem::take(&mut self.pending);
        for waiting in pending {
            if waiting.opens && (waiting.priced.is_none() || !carries) {
                self.event(
                    waiting.decided,
                    "entry_unfilled",
                    Some(&waiting.order),
                    json!({}),
                );
                continue;
            }
            if let Some((waiting, lapsed)) = self.at_close(waiting) {
                if lapsed {
                    self.event(
                        waiting.decided,
                        "order_lapsed",
                        Some(&waiting.order),
                        json!({}),
                    );
                }
                self.unfilled(waiting);
            }
        }
        self.book_held_entries();
        self.unseen_at_close();
        self.totals.charges = self.charges.total_paise();
        self.totals.net_pnl = self
            .totals
            .gross_pnl
            .zip(self.totals.charges)
            .and_then(|(gross, charges)| gross.checked_sub(charges));
    }

    pub(super) fn at_close(&mut self, waiting: Pending) -> Option<(Pending, bool)> {
        if let Some(priced) = waiting.priced {
            self.filled(waiting, priced);
            return None;
        }
        if let Some(last) = waiting.last_touch {
            let detail = json!({
                "delay_seconds": self.context.model.latency(),
                "waited_seconds": last.second.saturating_sub(waiting.ready()),
            });
            self.event(
                last.second,
                "filled_before_its_delay",
                Some(&waiting.order),
                detail,
            );
            self.filled(waiting, last);
            return None;
        }
        let touch = match waiting.intent {
            Intent::Market => Some(decision_touch(&waiting)),
            Intent::StopMarket { .. } => waiting.triggered.map(|triggered| triggered.touch),
            Intent::Limit { .. } => None,
        };
        let Some(touch) = touch else {
            return Some((waiting, true));
        };
        let Some(price) = touch.filter(|_| self.context.model.falls_back_to_decision_touch())
        else {
            return Some((waiting, false));
        };
        let second = waiting.ready();
        self.event(
            second,
            "filled_at_decision_touch",
            Some(&waiting.order),
            json!({}),
        );
        self.filled(
            waiting,
            Filled {
                second,
                price,
                displayed: None,
                at_decision_touch: true,
                unfilled_at_close: false,
                floored_from: None,
            },
        );
        None
    }

    pub(super) fn into_day(self) -> Day {
        Day {
            fills: self.fills,
            trades: self.trades,
            events: self.events,
            totals: DayTotals {
                booked: self.charges,
                ..self.totals
            },
            floors: self.floors,
            entry_ivs: self.entry_ivs,
        }
    }

    fn last_trade(&self, waiting: &Pending) -> Option<(u64, i64)> {
        let position = self.position(waiting.order.leg)?;
        let (second, price) = position.last_ltp?;
        let since_exit = second >= waiting.ready();
        let on_candles = matches!(self.context.model, Model::Candle { .. });
        let is_todays = second >= unix_second(self.context.date, Time::MIDNIGHT);
        let has_data_since = self.stepped_to >= waiting.ready();
        (since_exit || (on_candles && is_todays && has_data_since)).then_some((second, price))
    }

    pub(super) fn unfilled(&mut self, mut waiting: Pending) {
        let valued = self.last_trade(&waiting);
        self.event(
            waiting.decided,
            "unfilled_at_close",
            Some(&waiting.order),
            json!({ "valued": valued.is_some() }),
        );
        match valued {
            Some((traded, price)) => {
                self.event(
                    waiting.decided,
                    PRICED_AT_LAST_TRADE,
                    Some(&waiting.order),
                    json!({ "price_paise": price, "traded_ts": traded * 1000 }),
                );
                if traded < waiting.ready() {
                    waiting.decision.ltp = Some(price);
                    waiting.seen_waits = false;
                }
                let second = traded.max(waiting.ready());
                self.filled(
                    waiting,
                    Filled {
                        second,
                        price,
                        displayed: None,
                        at_decision_touch: false,
                        unfilled_at_close: true,
                        floored_from: None,
                    },
                )
            }
            None => {
                self.today.unfilled.push(waiting.order.leg);
                let Some(index) = self
                    .open
                    .iter()
                    .position(|position| position.leg == waiting.order.leg)
                else {
                    return;
                };
                self.cycle.spoiled = true;
                self.book_entry(index, InstrumentKind::EquityDelivery);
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
}
