use crate::exposure::holding::{date_of, second_of};
use crate::metrics::positions::Books;
use crate::results::events::Event;
use crate::results::fills::FillReason;
use crate::results::trades::Trade;
use serde_json::Value;
use std::collections::BTreeSet;
use time::Date;

pub const LAZY_ARMED: &str = "lazy_armed";
pub const STOP_LOSS: &str = "stop_loss";
pub const TARGET: &str = "target";
pub const NO_DOCUMENT: &str = "no_document";
pub const NO_STOPPED_TRADE: &str = "no_stopped_trade";
pub const NO_OTHER_LEG: &str = "no_other_leg";
pub const OTHER_LEG_NOT_ENDED: &str = "other_leg_not_ended";
pub const SETTLED: &str = "settled";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Legs {
    pub ids: Vec<String>,
    pub books: Books,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldTo {
    pub second: u64,
    pub date: Date,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stop<'a> {
    pub date: Date,
    pub ts: i64,
    pub by: String,
    pub on: String,
    pub trade: Option<&'a Trade>,
    pub held_to: Result<HeldTo, &'static str>,
}

fn named(event: &Event) -> Option<(String, String)> {
    let detail: Value = serde_json::from_str(&event.detail).ok()?;
    let by = detail.get("by")?.as_str()?.to_string();
    let on = detail.get("on")?.as_str()?.to_string();
    Some((by, on))
}

fn closed_by(on: &str) -> &'static [FillReason] {
    match on {
        STOP_LOSS => &[FillReason::StopLoss, FillReason::Trail],
        TARGET => &[FillReason::Target],
        _ => &[],
    }
}

fn stopped<'a>(trades: &'a [Trade], legs: &Legs, by: &str, on: &str, ts: i64) -> Option<&'a Trade> {
    let leg = legs.ids.iter().position(|id| id == by)?;
    trades.iter().find(|trade| {
        usize::from(trade.leg) == leg
            && trade.entry_ts <= ts
            && trade.exit_ts.is_some_and(|exit| exit >= ts)
            && closed_by(on).contains(&trade.exit_reason)
    })
}

fn held_to(
    trades: &[Trade],
    books: &Books,
    stopped: &Trade,
    ts: i64,
) -> Result<HeldTo, &'static str> {
    let book = books.of_leg(stopped.leg);
    let others: Vec<&Trade> = trades
        .iter()
        .filter(|trade| {
            trade.trade_id != stopped.trade_id
                && books.of_leg(trade.leg) == book
                && trade.entry_ts <= ts
                && trade.exit_ts.is_none_or(|exit| exit >= ts)
        })
        .collect();
    let mut ends = Vec::with_capacity(others.len());
    for trade in &others {
        ends.push((trade.exit_ts.ok_or(OTHER_LEG_NOT_ENDED)?, *trade));
    }
    let (end, last) = ends
        .into_iter()
        .max_by_key(|(end, _)| *end)
        .ok_or(NO_OTHER_LEG)?;
    if last.exit_reason == FillReason::Expiry {
        return Err(SETTLED);
    }
    let second = second_of(end).ok_or(NO_OTHER_LEG)?;
    let date = date_of(second).ok_or(NO_OTHER_LEG)?;
    Ok(HeldTo { second, date })
}

fn stop_of<'a>(
    event: &Event,
    (by, on): (String, String),
    trades: &'a [Trade],
    legs: Option<&Legs>,
) -> Stop<'a> {
    let found = legs.and_then(|legs| stopped(trades, legs, &by, &on, event.ts));
    let held_to = match (legs, found) {
        (None, _) => Err(NO_DOCUMENT),
        (Some(_), None) => Err(NO_STOPPED_TRADE),
        (Some(legs), Some(trade)) => held_to(trades, &legs.books, trade, event.ts),
    };
    Stop {
        date: event.date,
        ts: event.ts,
        by,
        on,
        trade: found,
        held_to,
    }
}

pub fn stops_of<'a>(events: &[Event], trades: &'a [Trade], legs: Option<&Legs>) -> Vec<Stop<'a>> {
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();
    for event in events.iter().filter(|event| event.kind == LAZY_ARMED) {
        let Some(names) = named(event) else {
            continue;
        };
        if seen.insert((event.date, event.ts, names.clone())) {
            found.push(stop_of(event, names, trades, legs));
        }
    }
    found
}
