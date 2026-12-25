use super::book::Sim;
use super::day::{Day, DayTotals};
use super::intent::Intent;
use super::order::{Pending, decision_touch};
use super::record::{Filled, trade_row};
use super::settle::SpotProxy;
use crate::tables::InstrumentKind;
use serde_json::json;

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

    pub(super) fn unfilled(&mut self, waiting: Pending) {
        let valued = self
            .position(waiting.order.leg)
            .and_then(|position| position.last_ltp)
            .filter(|(second, _)| *second >= waiting.ready());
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
                    floored_from: None,
                },
            ),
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
