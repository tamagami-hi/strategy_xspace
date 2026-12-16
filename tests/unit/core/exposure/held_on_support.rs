use super::support::{Leg, Quote, STRIKE, frame, hand_trade, hand_view, ms, view_day, write_day};
use crate::exposure::held_on::price::Pricing;
use crate::exposure::held_on::row::HeldOnRow;
use crate::exposure::held_on::run::HeldOnRun;
use crate::exposure::held_on::stops::{Legs, LoneExit};
use crate::exposure::held_on::{HeldOn, HeldOnGiven};
use crate::exposure::step::ViewPart;
use crate::exposure::stored::StoredView;
use crate::exposure::walk::walk;
use crate::metrics::positions::Books;
use crate::results::daily::DataSource;
use crate::results::events::Event;
use crate::results::fills::{FillReason, Side};
use crate::results::support::key;
use crate::results::trades::{OptionType, Trade};
use serde_json::json;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use time::macros::{date, time};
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
        key: None,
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
        lone_exit: LoneExit {
            time: Some(time!(15:15)),
            delay_seconds: 1,
        },
    }
}

pub fn settlement(date: Date, spot_paise: Option<i64>) -> Event {
    Event {
        ts: ms(date, time!(15:30)),
        date,
        kind: "settlement".to_string(),
        leg: Some(1),
        key: Some(key("OPT:NFO:NIFTY:2026-11-03:2500000:PE")),
        detail: json!({ "spot_paise": spot_paise, "cash_paise": null }).to_string(),
    }
}

pub const ASK_AT_CLOSE: i64 = 10_010;
pub const BID_AT_CLOSE: i64 = 9_990;
pub const LTP_AT_CLOSE: i64 = 10_000;

pub fn quote(call: [i64; 3]) -> Quote {
    Quote {
        strike: STRIKE,
        call,
        put: [8_000, 7_990, 8_010],
    }
}

pub fn write_market(root: &Path, call_at_exit: [i64; 3]) {
    let frames = [
        frame(ms(DAY, time!(09:20)), &[quote([9_990, 9_980, 10_000])]),
        frame(ms(DAY, time!(10:00:01)), &[quote([10_400, 10_390, 10_410])]),
        frame(ms(DAY, time!(15:15:01)), &[quote(call_at_exit)]),
    ];
    write_day(root, DAY, EXPIRY, &frames);
}

pub fn trades(side: Side) -> Vec<Trade> {
    let mut stopped = held(
        1,
        0,
        time!(09:20),
        Some((time!(10:00:01), 10_400)),
        FillReason::StopLoss,
    );
    stopped.side = side;
    let other = held(
        2,
        1,
        time!(09:20),
        Some((time!(15:15:01), 8_000)),
        FillReason::TimeExit,
    );
    [stopped, other]
        .iter()
        .map(|leg| trade_of(leg, DAY))
        .collect()
}

pub fn stored_of(trades: Vec<Trade>, source: Option<DataSource>) -> StoredView {
    let mut day = view_day(DAY, Some(0));
    day.day.data_source = source;
    hand_view(trades, vec![day])
}

pub fn read(root: &Path, stored: &StoredView, run: &HeldOnRun) -> Vec<HeldOnRow> {
    let mut part = HeldOn::new(HeldOnGiven {
        trades: &stored.trades,
        days: &stored.days,
        run,
        kind: stored.kind,
        candle_folder: false,
    });
    let dates = part.dates();
    let source = stored.sources(root);
    walk(
        source,
        dates,
        &mut part,
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .unwrap();
    part.finish()
}
