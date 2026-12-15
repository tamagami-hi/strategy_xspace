use super::support::{Leg, STRIKE, hand_trade, ms};
use crate::exposure::held_on::price::Pricing;
use crate::exposure::held_on::run::HeldOnRun;
use crate::exposure::held_on::stops::Legs;
use crate::metrics::positions::Books;
use crate::results::events::Event;
use crate::results::fills::{FillReason, Side};
use crate::results::trades::{OptionType, Trade};
use serde_json::json;
use time::macros::date;
use time::{Date, Time};

pub const DAY: Date = date!(2026 - 10 - 26);
pub const EXPIRY: Date = date!(2026 - 11 - 03);
pub const IDS: [&str; 4] = ["ce", "pe", "hedge", "wing"];

pub struct Held {
    pub id: u32,
    pub leg: u16,
    pub side: Side,
    pub entry: Time,
    pub exit: Option<(Time, i64)>,
    pub reason: FillReason,
}

pub fn held(id: u32, leg: u16, entry: Time, exit: Option<(Time, i64)>, reason: FillReason) -> Held {
    Held {
        id,
        leg,
        side: Side::Sell,
        entry,
        exit,
        reason,
    }
}

pub fn trade_of(held: &Held, date: Date) -> Trade {
    let leg = Leg {
        id: held.id,
        option_type: if held.leg.is_multiple_of(2) {
            OptionType::Ce
        } else {
            OptionType::Pe
        },
        side: held.side,
        expiry: EXPIRY,
        entry: (ms(date, held.entry), 10_000),
        exit: held.exit.map(|(at, price)| (ms(date, at), price)),
    };
    Trade {
        leg: held.leg,
        strike: Some(STRIKE),
        exit_reason: held.reason,
        ..hand_trade(&leg, date)
    }
}

pub fn armed(date: Date, at: Time, lazy: u16, by: &str, on: &str) -> Event {
    Event {
        ts: ms(date, at),
        date,
        kind: "lazy_armed".to_string(),
        leg: Some(lazy),
        security_id: None,
        detail: json!({ "by": by, "on": on }).to_string(),
    }
}

pub fn run_of(events: Vec<Event>, fill_model: &str) -> HeldOnRun {
    HeldOnRun {
        events,
        legs: Some(Legs {
            ids: IDS.map(str::to_string).to_vec(),
            books: Books::one(),
        }),
        pricing: Pricing::of(fill_model, Some(50)),
    }
}
