use super::leg_risk::bare;
use crate::archive::support::{Cell, cell_frame, write_day_file};
use crate::backtest::support::{Bench, fields};
use crate::clock::unix_second;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::results::trades::{TRADES_FILE, Trade};
use crate::spec::document::Document;
use serde_json::json;
use time::Time;
use time::macros::{date, time};

const DAY: time::Date = date!(2026 - 10 - 28);
const ATM: i64 = 2_500_000;
const FLOOR: i64 = 5_000;
const CYCLES: u64 = 12;

fn second(at: Time) -> u64 {
    unix_second(DAY, at)
}

fn quoted(ltp: i64) -> Cell {
    Cell {
        ltp,
        oi: 1_000,
        volume: 10,
        bid: ltp - 10,
        ask: ltp + 10,
    }
}

fn day(call: impl Fn(u64) -> Cell) -> tempfile::TempDir {
    let morning = second(time!(09:15))..=second(time!(09:45));
    let close = second(time!(15:15))..=second(time!(15:15:05));
    let frames: Vec<Vec<u8>> = morning
        .chain(close)
        .map(|at| {
            let other = quoted(9_000);
            let rows = [
                (ATM - 10_000, other, other),
                (ATM, call(at), other),
                (ATM + 10_000, other, other),
            ];
            cell_frame(at * 1_000, ATM + 100, &rows)
        })
        .collect();
    let root = tempfile::tempdir().unwrap();
    let records: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day_file(root.path(), "NIFTY", "2026-10-28", "2026-11-03", &records);
    root
}

fn stopped_again_and_again(at: u64) -> Cell {
    let start = second(time!(09:20));
    if at < start || at >= start + 4 * CYCLES {
        return quoted(6_000);
    }
    match (at - start) % 4 {
        2 => quoted(7_100),
        3 => quoted(4_000),
        _ => quoted(6_000),
    }
}

fn sold_call(edit: impl FnOnce(&mut serde_json::Value)) -> Document {
    bare(|doc| {
        let mut leg = doc["legs"][0].clone();
        leg["strike"] =
            json!({ "type": "exact_strike", "strike_paise": ATM, "min_premium_paise": FLOOR });
        doc["legs"] = json!([leg]);
        edit(doc);
    })
}

fn run(archive: tempfile::TempDir, document: &Document) -> (Vec<Fill>, Vec<Event>, Vec<Trade>) {
    let bench = Bench::written(archive);
    let (folder, summary) = bench.run(document, fields(DAY, DAY));
    summary.unwrap();
    let read = |name| folder.path().join(name);
    let fills = read_table(&read(FILLS_FILE)).unwrap();
    let events = read_table(&read(EVENTS_FILE)).unwrap();
    let trades = read_table(&read(TRADES_FILE)).unwrap();
    (fills, events, trades)
}

fn refused(events: &[Event]) -> Vec<String> {
    events
        .iter()
        .filter(|event| event.kind == "order_refused")
        .map(|event| event.detail.clone())
        .collect()
}

fn most_held(fills: &[Fill]) -> i64 {
    fills
        .iter()
        .scan(0i64, |held, fill| {
            *held += if fill.opens { 1 } else { -1 };
            Some(*held)
        })
        .max()
        .unwrap_or(0)
}

#[test]
fn a_leg_with_max_count_9_enters_10_times_at_most_however_often_it_waits_on_its_floor() {
    let document = sold_call(|doc| {
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "points", "value_paise": 1_000 });
        doc["legs"][0]["reentry"] = json!({ "on": "stop_loss", "type": "re_asap", "max_count": 9 });
    });
    let (fills, events, trades) = run(day(stopped_again_and_again), &document);
    let opens: Vec<FillReason> = fills
        .iter()
        .filter(|fill| fill.opens)
        .map(|fill| fill.reason)
        .collect();
    let mut expected = vec![FillReason::Entry];
    expected.extend([FillReason::ReEntry; 9]);
    assert_eq!(opens, expected);
    let counts: Vec<i16> = trades.iter().map(|trade| trade.re_entry_count).collect();
    assert_eq!(counts, (0..=9).collect::<Vec<i16>>());
    let waits = events
        .iter()
        .filter(|event| event.kind == "under_min_premium")
        .count();
    assert_eq!(waits, 9);
    assert_eq!(most_held(&fills), 1);
    assert_eq!(refused(&events), Vec::<String>::new());
}

fn unfilled_for_a_while(at: u64) -> Cell {
    let ready = second(time!(09:30));
    if at < ready {
        return quoted(4_000);
    }
    if at > ready && at <= ready + 5 {
        return Cell {
            bid: 0,
            ..quoted(6_000)
        };
    }
    quoted(6_000)
}

#[test]
fn a_waiting_leg_never_opens_again_while_its_order_is_pending() {
    let (fills, events, _) = run(day(unfilled_for_a_while), &sold_call(|_| {}));
    let opened: Vec<(i64, i64, i64)> = fills
        .iter()
        .filter(|fill| fill.opens)
        .map(|fill| (fill.ts, fill.decision_ts, fill.fill_price))
        .collect();
    let ms = |at: Time| second(at) as i64 * 1_000;
    assert_eq!(opened, [(ms(time!(09:30:06)), ms(time!(09:30)), 5_990)]);
    assert_eq!(most_held(&fills), 1);
    assert_eq!(refused(&events), Vec::<String>::new());
    let waits: Vec<i64> = events
        .iter()
        .filter(|event| event.kind == "under_min_premium")
        .map(|event| event.ts)
        .collect();
    assert_eq!(waits, [ms(time!(09:20))]);
}
