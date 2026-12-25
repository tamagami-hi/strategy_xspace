use super::book::Sim;
use super::cycle::{Cycle, CycleEnd, DayRow};
use super::day::Day;
use super::record::{Position, trade_row};
use crate::clock::unix_second;
use crate::results::events::Event;
use crate::results::fills::FillReason;
use crate::results::trades::Trade;
use crate::splits::StockSplit;
use serde_json::json;
use time::Date;
use time::macros::time;

pub const HOLDING_UNCLOSED: &str = "holding_unclosed";
pub const HELD_ACROSS_SPLIT: &str = "held_across_split";

#[derive(Debug, Default)]
pub struct Carried {
    open: Vec<Position>,
    realised: Option<i64>,
    cycle: Cycle,
    ended: CycleEnd,
    across: Option<String>,
    counts_from: Option<i64>,
}

impl Carried {
    pub fn counts_from(&self) -> Option<i64> {
        self.counts_from
    }

    pub fn is_settled(&self) -> bool {
        self.open.is_empty() && self.realised.is_some()
    }

    pub fn cross(&mut self, split: &StockSplit) {
        self.across = Some(split.words());
    }

    pub fn is_across_a_split(&self) -> bool {
        self.across.is_some()
    }

    pub fn has_positions(&self) -> bool {
        !self.open.is_empty()
    }

    pub fn positions(&self) -> &[Position] {
        &self.open
    }

    pub fn take_ended(&mut self) -> CycleEnd {
        std::mem::take(&mut self.ended)
    }

    pub fn told(&mut self) {
        self.cycle.told = self.cycle.spoiled;
    }

    pub fn unclosed(
        &mut self,
        underlying: &str,
        date: Date,
        second: u64,
        first_trade: u32,
    ) -> (Vec<Trade>, Vec<Event>) {
        let mut trades = Vec::new();
        let mut events = Vec::new();
        for (index, position) in std::mem::take(&mut self.open).iter().enumerate() {
            let trade_id = first_trade + index as u32;
            trades.push(unclosed_row(underlying, position, date, trade_id));
            events.push(Event {
                ts: (second * 1000) as i64,
                date,
                kind: HOLDING_UNCLOSED.to_string(),
                leg: Some(position.leg),
                key: Some(position.instrument.key),
                detail: json!({ "unknown": "run_ended_without_exit", "expiry": position.instrument.expiry().map(|expiry| expiry.to_string()) }).to_string(),
            });
        }
        if !trades.is_empty() {
            self.realised = None;
        }
        (trades, events)
    }
}

fn unclosed_row(underlying: &str, position: &Position, date: Date, trade_id: u32) -> Trade {
    let expired = position
        .instrument
        .expiry()
        .is_some_and(|expiry| expiry <= date);
    let reason = match expired {
        true => FillReason::Expiry,
        false => FillReason::TimeExit,
    };
    trade_row(underlying, position, None, reason, trade_id)
}

impl<'a> Sim<'a> {
    pub fn trades_so_far(&self) -> Vec<Trade> {
        let date = self.context.date;
        let open = (self.next_trade..)
            .zip(&self.open)
            .map(|(id, position)| unclosed_row(&self.underlying, position, date, id));
        self.trades.iter().cloned().chain(open).collect()
    }

    pub fn resume(mut self, carried: Carried, marked_before: Option<i64>) -> Self {
        let context = self.context;
        let sim = &mut self;
        sim.open = carried.open;
        sim.realised = carried.realised;
        sim.day_base = marked_before;
        sim.cycle = carried.cycle;
        let expired: Vec<_> = sim
            .open
            .iter()
            .filter(|position| {
                position
                    .instrument
                    .expiry()
                    .is_some_and(|expiry| expiry < context.date)
            })
            .map(|position| position.leg)
            .collect();
        if !expired.is_empty() {
            sim.cycle.spoiled = true;
            sim.cycle.until_ts = (unix_second(context.date, time!(00:00)) * 1000) as i64;
        }
        for leg in expired {
            let index = sim
                .open
                .iter()
                .position(|position| position.leg == leg)
                .unwrap();
            let position = sim.open.remove(index);
            let trade = trade_row(
                &sim.underlying,
                &position,
                None,
                FillReason::Expiry,
                sim.next_trade,
            );
            sim.next_trade += 1;
            sim.book_trade(trade);
            let instrument = &position.instrument;
            let charged_on = (instrument.charged_on(context.exchange), instrument.kind());
            sim.book_unknown_charge(charged_on, "no_expiry_session");
            sim.events.push(Event {
                ts: (unix_second(context.date, time!(00:00)) * 1000) as i64,
                date: context.date,
                kind: "expiry_session_missing".to_string(),
                leg: Some(leg),
                key: Some(position.instrument.key),
                detail: json!({ "expiry": position.instrument.expiry().map(|expiry| expiry.to_string()), "unknown": "no_expiry_session" }).to_string(),
            });
        }
        if let Some(split) = carried.across {
            sim.leave_across(&split);
        }
        sim.today.carried = !sim.open.is_empty();
        self
    }

    fn leave_across(&mut self, split: &str) {
        let ts = (unix_second(self.context.date, time!(00:00)) * 1000) as i64;
        for position in std::mem::take(&mut self.open) {
            let trade = trade_row(
                &self.underlying,
                &position,
                None,
                FillReason::TimeExit,
                self.next_trade,
            );
            self.next_trade += 1;
            self.book_trade(trade);
            self.events.push(Event {
                ts,
                date: self.context.date,
                kind: HELD_ACROSS_SPLIT.to_string(),
                leg: Some(position.leg),
                key: Some(position.instrument.key),
                detail: json!({ "split": split, "unknown": "held_across_split" }).to_string(),
            });
            if !self.cycle.spoiled {
                self.cycle.split = Some(split.to_string());
            }
            self.cycle.until_ts = ts;
        }
        self.cycle.spoiled |= self.cycle.split.is_some();
    }

    pub fn carry_day(mut self, second: u64, final_day: bool) -> (Day, Carried, Option<i64>, bool) {
        self.end_session(true);
        let ended = self.cycle_end(second);
        let exposed = ended.row != DayRow::Whole { exposed: false };
        if final_day {
            let mut carried = Carried {
                open: std::mem::take(&mut self.open),
                realised: self.realised,
                ..Carried::default()
            };
            let (trades, events) =
                carried.unclosed(&self.underlying, self.context.date, second, self.next_trade);
            self.next_trade += trades.len() as u32;
            for trade in trades {
                self.book_trade(trade);
            }
            self.events.extend(events);
        }
        let start = unix_second(self.context.date, time!(00:00));
        let mut marked = self.realised;
        for position in &self.open {
            let price = position.last_ltp.filter(|(captured, _)| *captured >= start);
            marked = marked
                .zip(price.and_then(|(_, price)| position.pnl_at(price)))
                .and_then(|(sum, part)| sum.checked_add(part));
            self.events.push(Event {
                ts: (second * 1000) as i64,
                date: self.context.date,
                kind: "holding_mark".to_string(),
                leg: Some(position.leg),
                key: Some(position.instrument.key),
                detail: json!({
                    "ltp_paise": price.map(|(_, price)| price),
                    "captured_second": position.last_ltp.map(|(captured, _)| captured),
                    "age_seconds": position.last_ltp.map(|(captured, _)| second.saturating_sub(captured)),
                    "unknown": price.is_none().then_some("no_session_price"),
                }).to_string(),
            });
        }
        self.totals.gross_pnl = match exposed {
            true => marked
                .zip(self.day_base)
                .and_then(|(marked, before)| marked.checked_sub(before)),
            false => Some(0),
        };
        self.totals.net_pnl = self
            .totals
            .gross_pnl
            .zip(self.totals.charges)
            .and_then(|(gross, charges)| gross.checked_sub(charges));
        let of_one_holding = self.realised.is_some() && ended.before.is_none();
        let carried = Carried {
            open: std::mem::take(&mut self.open),
            realised: self.realised,
            cycle: ended.cycle.clone(),
            ended,
            across: None,
            counts_from: self.day_base.filter(|_| marked.is_none() && of_one_holding),
        };
        (self.into_day(), carried, marked, exposed)
    }
}
