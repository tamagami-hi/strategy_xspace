use super::leg_risk::{Row, fills_of};
use crate::backtest::support::{Bench, fields, read_only};
use crate::clock::unix_second;
use crate::results::fills::FillReason::{self, Entry, OverallSl, ReEntry, StopLoss, TimeExit};
use crate::results::fills::Side::{self, Buy, Sell};
use crate::spec::document::Document;
use crate::spec::support::example_a;
use serde_json::{Value, json};
use time::macros::{date, time};
use time::{Date, Time};

pub(super) const PUT_DAY: Date = date!(2026 - 11 - 04);
pub(super) const CALL_DAY: Date = date!(2026 - 11 - 05);
pub(super) const SPIKE: &str = "straddle(\"atm\") > param(\"k\") * lowest(straddle(\"atm\"), 30m)";
pub(super) const FALLING: &str = "spot < ago(spot, 15m)";
pub(super) const RISING: &str = "spot > ago(spot, 15m)";

fn ms(day: Date, at: Time) -> i64 {
    unix_second(day, at) as i64 * 1000
}

pub(super) fn row(
    day: Date,
    (at, decided): (Time, Time),
    leg: u16,
    side: Side,
    price: i64,
    reason: FillReason,
) -> Row {
    (ms(day, at), ms(day, decided), leg, side, price, reason)
}

pub(super) fn entered(at: (Time, Time), leg: u16, side: Side, price: i64) -> Row {
    row(PUT_DAY, at, leg, side, price, Entry)
}

pub(super) fn leg(id: &str, side: &str, action: &str, selection: &str) -> Value {
    json!({
        "id": id,
        "instrument": { "type": "option", "side": side },
        "action": action,
        "lots": 1,
        "strike": { "type": "strike_type", "selection": selection },
        "risk": { "stop_loss": null, "target": null, "check_on": { "type": "ltp" } },
        "reentry": null,
        "momentum": null
    })
}

pub(super) fn side(expr: &str, open: &[&str]) -> Value {
    json!({ "expr": expr, "open": open })
}

pub(super) fn book(legs: Vec<Value>, sides: Vec<Value>, edit: impl FnOnce(&mut Value)) -> Document {
    let mut doc = example_a();
    doc["parameters"] = json!({ "k": { "value": 1.1, "sweep": { "values": [1.05, 1.1, 1.2] } } });
    doc["timing"] = json!({
        "entry": { "between": ["09:20:00", "14:30:00"] },
        "exit_time": "15:15:00",
        "no_reentry_after": null
    });
    doc["filters"]["dte"] = Value::Null;
    doc["overall_risk"] = Value::Null;
    doc["legs"] = Value::Array(legs);
    doc["entry"] = json!({ "type": "condition_sides", "max_entries": 2, "sides": sides });
    edit(&mut doc);
    read_only(&doc)
}

fn spreads(put_side: &str, call_side: &str, call_first: bool) -> Document {
    let legs = vec![
        leg("pe_short", "PE", "sell", "ATM"),
        leg("pe_hedge", "PE", "buy", "OTM4"),
        leg("ce_short", "CE", "sell", "ATM"),
        leg("ce_hedge", "CE", "buy", "OTM4"),
    ];
    let puts = side(put_side, &["pe_short", "pe_hedge"]);
    let calls = side(call_side, &["ce_short", "ce_hedge"]);
    let sides = if call_first {
        vec![calls, puts]
    } else {
        vec![puts, calls]
    };
    book(legs, sides, |_| {})
}

pub(super) fn shorts(edit: impl FnOnce(&mut Value)) -> Document {
    let legs = vec![
        leg("pe_short", "PE", "sell", "ATM"),
        leg("ce_short", "CE", "sell", "ATM"),
    ];
    let falling = format!("{SPIKE} and {FALLING}");
    let sides = vec![side(&falling, &["pe_short"]), side(RISING, &["ce_short"])];
    book(legs, sides, |doc| {
        doc["timing"]["entry"]["between"] = json!(["09:45:00", "14:30:00"]);
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": 10 });
        edit(doc);
    })
}

pub(super) fn run(document: &Document, from: Date, to: Date) -> Vec<Row> {
    let bench = Bench::sides();
    let (folder, result) = bench.run(document, fields(from, to));
    result.unwrap();
    fills_of(folder.path())
}

#[test]
fn a_put_side_one_day_and_a_call_side_the_next_each_open_only_their_legs() {
    let falling = format!("{SPIKE} and {FALLING}");
    let rising = format!("{SPIKE} and {RISING}");
    let rows = run(&spreads(&falling, &rising, false), PUT_DAY, CALL_DAY);
    let (opened, exit) = (
        (time!(09:50:01), time!(09:50)),
        (time!(15:15:01), time!(15:15)),
    );
    assert_eq!(
        rows,
        [
            row(PUT_DAY, opened, 0, Sell, 10_780, Entry),
            row(PUT_DAY, opened, 1, Buy, 4_800, Entry),
            row(PUT_DAY, exit, 0, Buy, 7_305, TimeExit),
            row(PUT_DAY, exit, 1, Sell, 1_285, TimeExit),
            row(CALL_DAY, opened, 2, Sell, 10_680, Entry),
            row(CALL_DAY, opened, 3, Buy, 4_700, Entry),
            row(CALL_DAY, exit, 2, Buy, 8_005, TimeExit),
            row(CALL_DAY, exit, 3, Sell, 1_985, TimeExit),
        ]
    );
}

#[test]
fn two_sides_rising_in_one_second_enter_the_first_listed() {
    let at = (time!(09:50:01), time!(09:50));
    let exit = (time!(15:15:01), time!(15:15));
    let puts_first = run(&spreads(SPIKE, SPIKE, false), PUT_DAY, PUT_DAY);
    assert_eq!(
        puts_first,
        [
            entered(at, 0, Sell, 10_780),
            entered(at, 1, Buy, 4_800),
            row(PUT_DAY, exit, 0, Buy, 7_305, TimeExit),
            row(PUT_DAY, exit, 1, Sell, 1_285, TimeExit),
        ]
    );
    let calls_first = run(&spreads(SPIKE, SPIKE, true), PUT_DAY, PUT_DAY);
    assert_eq!(
        calls_first,
        [
            entered(at, 2, Sell, 11_195),
            entered(at, 3, Buy, 5_215),
            row(PUT_DAY, exit, 2, Buy, 10_515, TimeExit),
            row(PUT_DAY, exit, 3, Sell, 4_495, TimeExit),
        ]
    );
}

fn stopped_put() -> [Row; 2] {
    [
        entered((time!(09:50:01), time!(09:50)), 0, Sell, 10_780),
        row(
            PUT_DAY,
            (time!(10:05:01), time!(10:05)),
            0,
            Buy,
            12_300,
            StopLoss,
        ),
    ]
}

#[test]
fn after_a_stop_leaves_every_leg_flat_the_other_side_enters_on_its_rise() {
    let rows = run(&shorts(|_| {}), PUT_DAY, PUT_DAY);
    let mut wanted = stopped_put().to_vec();
    wanted.push(entered((time!(10:20:01), time!(10:20)), 1, Sell, 9_495));
    wanted.push(row(
        PUT_DAY,
        (time!(15:15:01), time!(15:15)),
        1,
        Buy,
        7_515,
        TimeExit,
    ));
    assert_eq!(rows, wanted);
}

#[test]
fn max_entries_counts_the_entries_of_every_side_together() {
    let rows = run(
        &shorts(|doc| doc["entry"]["max_entries"] = json!(1)),
        PUT_DAY,
        PUT_DAY,
    );
    assert_eq!(rows, stopped_put());
}

#[test]
fn a_side_waits_while_another_side_s_leg_waits_to_re_enter() {
    let document = shorts(|doc| {
        doc["legs"][0]["reentry"] = json!({ "on": "stop_loss", "type": "re_cost", "max_count": 1 });
    });
    let rows = run(&document, PUT_DAY, PUT_DAY);
    let mut wanted = stopped_put().to_vec();
    wanted.push(row(
        PUT_DAY,
        (time!(10:30:01), time!(10:30)),
        0,
        Sell,
        8_285,
        ReEntry,
    ));
    wanted.push(row(
        PUT_DAY,
        (time!(15:15:01), time!(15:15)),
        0,
        Buy,
        7_305,
        TimeExit,
    ));
    assert_eq!(rows, wanted);
}

#[test]
fn an_overall_re_entry_re_enters_the_side_the_overall_stop_closed() {
    let document = shorts(|doc| {
        doc["legs"][0]["risk"]["stop_loss"] = Value::Null;
        doc["overall_risk"] = json!({
            "stop_loss": { "type": "mtm", "value_paise": -50_000 },
            "target": null,
            "trailing": null,
            "lock_and_trail": null,
            "check_on": { "type": "ltp" }
        });
        doc["overall_reentry"] = json!({ "on": "stop_loss", "type": "re_asap", "max_count": 1 });
    });
    let rows = run(&document, PUT_DAY, PUT_DAY);
    assert_eq!(
        rows,
        [
            entered((time!(09:50:01), time!(09:50)), 0, Sell, 10_780),
            row(
                PUT_DAY,
                (time!(10:05:01), time!(10:05)),
                0,
                Buy,
                12_300,
                OverallSl
            ),
            row(
                PUT_DAY,
                (time!(10:20), time!(10:05:01)),
                0,
                Sell,
                10_990,
                ReEntry
            ),
            row(
                PUT_DAY,
                (time!(15:15:01), time!(15:15)),
                0,
                Buy,
                7_305,
                TimeExit
            ),
        ]
    );
}

#[test]
fn a_side_reads_the_straddle_s_vwap_of_the_minutes_ended_by_each_second() {
    let gated = format!("straddle(\"atm\") > 1.12 * straddle_vwap(\"atm\") and {FALLING}");
    let rows = run(&spreads(&gated, "false", false), PUT_DAY, PUT_DAY);
    let (opened, exit) = (
        (time!(10:05:01), time!(10:05)),
        (time!(15:15:01), time!(15:15)),
    );
    assert_eq!(
        rows,
        [
            entered(opened, 0, Sell, 12_280),
            entered(opened, 1, Buy, 6_300),
            row(PUT_DAY, exit, 0, Buy, 7_305, TimeExit),
            row(PUT_DAY, exit, 1, Sell, 1_285, TimeExit),
        ]
    );
}
