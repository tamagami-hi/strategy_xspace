use super::leg_risk::bare;
use crate::archive::support::{Cell, cell_frame, write_day_file};
use crate::backtest::support::{Bench, fields};
use crate::clock::unix_second;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::Time;
use time::macros::{date, time};

const DAY: time::Date = date!(2026 - 10 - 28);
const ATM: i64 = 2_500_000;
const FLOOR: i64 = 5_000;

pub(super) struct Frame {
    pub(super) spot: i64,
    pub(super) call: Cell,
    pub(super) put: Cell,
    pub(super) listed: bool,
}

pub(super) fn second(at: Time) -> u64 {
    unix_second(DAY, at)
}

pub(super) fn ms(at: Time) -> i64 {
    second(at) as i64 * 1_000
}

pub(super) fn quoted(ltp: i64) -> Cell {
    Cell {
        ltp,
        oi: 1_000,
        volume: 10,
        bid: ltp - 10,
        ask: ltp + 10,
    }
}

pub(super) fn plain(call: i64, put: i64) -> Frame {
    Frame {
        spot: ATM + 100,
        call: quoted(call),
        put: quoted(put),
        listed: true,
    }
}

pub(super) fn day(frame: impl Fn(u64) -> Frame) -> tempfile::TempDir {
    let morning = second(time!(09:15))..=second(time!(09:45));
    let close = second(time!(15:15))..=second(time!(15:15:05));
    let frames: Vec<Vec<u8>> = morning
        .chain(close)
        .map(|at| {
            let Frame {
                spot,
                call,
                put,
                listed,
            } = frame(at);
            let other = quoted(9_000);
            let mut rows = vec![(ATM - 10_000, other, other)];
            if listed {
                rows.push((ATM, call, put));
            }
            rows.push((ATM + 10_000, other, other));
            cell_frame(at * 1_000, spot, &rows)
        })
        .collect();
    let root = tempfile::tempdir().unwrap();
    let records: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day_file(root.path(), "NIFTY", "2026-10-28", "2026-11-03", &records);
    root
}

pub(super) fn run(archive: tempfile::TempDir, document: &Document) -> (Vec<Fill>, Vec<Event>) {
    let bench = Bench::written(archive);
    let (folder, summary) = bench.run(document, fields(DAY, DAY));
    summary.unwrap();
    let fills = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let events = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    (fills, events)
}

pub(super) fn opened(fills: &[Fill]) -> Vec<(i64, i64, u16, FillReason)> {
    let opens = fills.iter().filter(|fill| fill.opens);
    opens
        .map(|fill| (fill.ts, fill.decision_ts, fill.leg, fill.reason))
        .collect()
}

pub(super) fn said(events: &[Event], kind: &str) -> Vec<(i64, Option<u16>, String)> {
    let found = events.iter().filter(|event| event.kind == kind);
    found
        .map(|event| (event.ts, event.leg, event.detail.clone()))
        .collect()
}

fn one_call(edit: impl FnOnce(&mut Value)) -> Document {
    bare(|doc| {
        doc["legs"] = json!([doc["legs"][0].clone()]);
        edit(doc);
    })
}

fn unpriced_at_9_25(at: u64) -> Frame {
    let priced = if at < second(time!(09:30)) {
        4_000
    } else {
        6_000
    };
    let blind = (second(time!(09:25))..=second(time!(09:25:02))).contains(&at);
    Frame {
        spot: if blind { 0 } else { ATM + 100 },
        ..plain(priced, 9_000)
    }
}

#[test]
fn a_floored_leg_waits_through_seconds_its_rule_cannot_price_and_opens_when_it_qualifies() {
    let document = one_call(|doc| doc["legs"][0]["strike"]["min_premium_paise"] = json!(FLOOR));
    let (fills, events) = run(day(unpriced_at_9_25), &document);
    assert_eq!(
        opened(&fills),
        [(ms(time!(09:30:01)), ms(time!(09:30)), 0, FillReason::Entry)]
    );
    assert_eq!(said(&events, "unresolved_leg"), []);
    assert_eq!(said(&events, "under_min_premium").len(), 1);
}

fn stopped_then_unpriced(at: u64) -> Frame {
    let price = if (second(time!(09:22))..second(time!(09:22:01))).contains(&at) {
        7_100
    } else {
        6_000
    };
    Frame {
        spot: if at == second(time!(09:22:01)) {
            0
        } else {
            ATM + 100
        },
        ..plain(price, 9_000)
    }
}

fn stopped_call(floor: Value) -> Document {
    one_call(|doc| {
        doc["legs"][0]["strike"]["min_premium_paise"] = floor;
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "points", "value_paise": 1_000 });
        doc["legs"][0]["reentry"] = json!({ "on": "stop_loss", "type": "re_asap", "max_count": 1 });
    })
}

#[test]
fn a_re_entry_that_cannot_price_waits_with_a_floor_and_is_given_up_without_one() {
    let entry = (ms(time!(09:20:01)), ms(time!(09:20)), 0, FillReason::Entry);
    let again = (
        ms(time!(09:22:03)),
        ms(time!(09:22:02)),
        0,
        FillReason::ReEntry,
    );
    let (fills, events) = run(day(stopped_then_unpriced), &stopped_call(json!(FLOOR)));
    assert_eq!(opened(&fills), [entry, again]);
    assert_eq!(said(&events, "unresolved_leg"), []);
    let (fills, events) = run(day(stopped_then_unpriced), &stopped_call(Value::Null));
    assert_eq!(opened(&fills), [entry]);
    let given_up = (
        ms(time!(09:22:01)),
        Some(0),
        r#"{"reason":"no_spot"}"#.to_string(),
    );
    assert_eq!(said(&events, "unresolved_leg"), [given_up]);
}

fn unlisted_at_9_25(at: u64) -> Frame {
    Frame {
        listed: at != second(time!(09:25)),
        ..unpriced_at_9_25(at)
    }
}

#[test]
fn a_strike_not_listed_for_the_day_ends_a_floor_wait() {
    let document = one_call(|doc| {
        doc["legs"][0]["strike"] =
            json!({ "type": "exact_strike", "strike_paise": ATM, "min_premium_paise": FLOOR });
    });
    let (fills, events) = run(day(unlisted_at_9_25), &document);
    assert_eq!(opened(&fills), []);
    let ended = (
        ms(time!(09:25)),
        Some(0),
        r#"{"reason":"strike_not_listed"}"#.to_string(),
    );
    assert_eq!(said(&events, "unresolved_leg"), [ended]);
}
