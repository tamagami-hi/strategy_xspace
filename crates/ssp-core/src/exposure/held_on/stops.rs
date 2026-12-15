use super::run::HeldOnRun;
use crate::clock::unix_second;
use crate::exposure::holding::{date_of, second_of};
use crate::metrics::positions::Books;
use crate::results::events::Event;
use crate::results::fills::FillReason;
use crate::results::trades::Trade;
use crate::sim::settle::intrinsic;
use serde_json::Value;
use std::collections::BTreeSet;
use time::{Date, Time};

pub const LAZY_ARMED: &str = "lazy_armed";
pub const STOP_LOSS: &str = "stop_loss";
pub const TARGET: &str = "target";
pub const NO_DOCUMENT: &str = "no_document";
pub const NO_STOPPED_TRADE: &str = "no_stopped_trade";
pub const NO_TIME_EXIT: &str = "no_time_exit";
pub const OTHER_LEG_NOT_ENDED: &str = "other_leg_not_ended";
pub const NOT_EXPIRING: &str = "not_expiring";
pub const NO_SETTLEMENT_SPOT: &str = "no_settlement_spot";
const SETTLEMENT_EVENT: &str = "settlement";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Legs {
    pub ids: Vec<String>,
    pub books: Books,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoneExit {
    pub time: Option<Time>,
    pub delay_seconds: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HeldTo {
    pub second: u64,
    pub date: Date,
    pub settlement: Option<i64>,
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

fn lone(exit: LoneExit, date: Date) -> Result<HeldTo, &'static str> {
    let decided = unix_second(date, exit.time.ok_or(NO_TIME_EXIT)?);
    Ok(HeldTo {
        second: decided + exit.delay_seconds,
        date,
        settlement: None,
    })
}

fn settled(events: &[Event], stopped: &Trade, at: HeldTo) -> Result<HeldTo, &'static str> {
    if stopped.expiry != Some(at.date) {
        return Err(NOT_EXPIRING);
    }
    let spot = events
        .iter()
        .filter(|event| event.kind == SETTLEMENT_EVENT && event.date == at.date)
        .find_map(|event| {
            let detail: Value = serde_json::from_str(&event.detail).ok()?;
            detail.get("spot_paise")?.as_i64()
        })
        .ok_or(NO_SETTLEMENT_SPOT)?;
    let cash = match (stopped.option_type, stopped.strike) {
        (Some(option_type), Some(strike)) => intrinsic(option_type, strike, spot),
        (Some(_), None) => None,
        (None, _) => Some(spot),
    };
    Ok(HeldTo {
        settlement: Some(cash.ok_or(NO_SETTLEMENT_SPOT)?),
        ..at
    })
}

fn held_to(
    run: &HeldOnRun,
    trades: &[Trade],
    (stopped, date, ts): (&Trade, Date, i64),
) -> Result<HeldTo, &'static str> {
    let books = &run.legs.as_ref().ok_or(NO_DOCUMENT)?.books;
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
    let Some((end, last)) = ends.into_iter().max_by_key(|(end, _)| *end) else {
        return lone(run.lone_exit, date);
    };
    let second = second_of(end).ok_or(OTHER_LEG_NOT_ENDED)?;
    let at = HeldTo {
        second,
        date: date_of(second).ok_or(OTHER_LEG_NOT_ENDED)?,
        settlement: None,
    };
    match last.exit_reason {
        FillReason::Expiry => settled(&run.events, stopped, at),
        _ => Ok(at),
    }
}

fn stop_of<'a>(
    event: &Event,
    (by, on): (String, String),
    run: &HeldOnRun,
    trades: &'a [Trade],
) -> Stop<'a> {
    let legs = run.legs.as_ref();
    let found = legs.and_then(|legs| stopped(trades, legs, &by, &on, event.ts));
    let held_to = match (legs, found) {
        (None, _) => Err(NO_DOCUMENT),
        (Some(_), None) => Err(NO_STOPPED_TRADE),
        (Some(_), Some(trade)) => held_to(run, trades, (trade, event.date, event.ts)),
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

pub fn stops_of<'a>(run: &HeldOnRun, trades: &'a [Trade]) -> Vec<Stop<'a>> {
    let mut seen = BTreeSet::new();
    let mut found = Vec::new();
    for event in run.events.iter().filter(|event| event.kind == LAZY_ARMED) {
        let Some(names) = named(event) else {
            continue;
        };
        if seen.insert((event.date, event.ts, names.clone())) {
            found.push(stop_of(event, names, run, trades));
        }
    }
    found
}
