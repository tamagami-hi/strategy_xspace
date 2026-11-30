use super::condition_sides::{
    CALL_DAY, FALLING, PUT_DAY, RISING, SPIKE, book, entered, leg, row, run, shorts, side,
};
use super::conditions::condition;
use super::leg_risk::{DAY_1, Row, bare, run as run_example};
use crate::backtest::support::read_only;
use crate::clock::unix_second;
use crate::results::fills::FillReason::{
    Entry, OverallSl, ReEntry, Signal, StopLoss, Target, TimeExit,
};
use crate::results::fills::Side::{Buy, Sell};
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::macros::time;
use time::{Date, Time};

const EDGES: &str =
    "(time >= 09:20:00 and time < 09:24:00) or (time >= 12:30:00 and time < 13:00:00)";

fn ms(day: Date, at: Time) -> i64 {
    unix_second(day, at) as i64 * 1000
}

fn on_day_1(
    at: Time,
    decided: Time,
    side: crate::results::fills::Side,
    price: i64,
    reason: crate::results::fills::FillReason,
) -> Row {
    (ms(DAY_1, at), ms(DAY_1, decided), 0, side, price, reason)
}

fn waiting_to_re_enter(doc: &mut Value) {
    let mut call = doc["legs"][0].clone();
    call["strike"] = json!({ "type": "exact_strike", "strike_paise": 2_500_000 });
    call["risk"]["stop_loss"] = json!({ "type": "pct", "value": 20 });
    call["reentry"] = json!({ "on": "stop_loss", "type": "re_cost", "max_count": 1 });
    doc["legs"] = json!([call]);
    doc["timing"]["no_reentry_after"] = Value::Null;
}

fn cleared() -> Vec<Row> {
    vec![
        on_day_1(time!(09:20:01), time!(09:20), Sell, 10_140, Entry),
        on_day_1(time!(11:42:17), time!(11:42:16), Buy, 12_690, StopLoss),
        on_day_1(time!(13:05:43), time!(12:30), Sell, 10_130, Entry),
        on_day_1(time!(13:59:59), time!(13:05:45), Buy, 10_710, Signal),
    ]
}

#[test]
fn a_condition_entry_clears_the_re_entry_waiting_on_a_leg_it_opens() {
    let window = ["09:20:00", "14:20:00"];
    let document = condition(window, EDGES, 2, &["time >= 13:05:45"], waiting_to_re_enter);
    assert_eq!(run_example(&document), cleared());
}

#[test]
fn a_side_s_entry_clears_the_re_entry_waiting_on_a_leg_it_opens() {
    let document = bare(|doc| {
        waiting_to_re_enter(doc);
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "14:20:00"] });
        doc["entry"] = json!({
            "type": "condition_sides", "max_entries": 2,
            "sides": [{ "expr": EDGES, "open": ["ce_short"] }]
        });
        doc["exit_conditions"] = json!([{ "expr": "time >= 13:05:45", "exit": "all" }]);
    });
    assert_eq!(run_example(&document), cleared());
}

fn two_shorts(sides: Vec<Value>, edit: impl FnOnce(&mut Value)) -> Document {
    let legs = vec![
        leg("pe_short", "PE", "sell", "ATM"),
        leg("ce_short", "CE", "sell", "ATM"),
    ];
    book(legs, sides, |doc| {
        doc["timing"]["entry"]["between"] = json!(["09:45:00", "14:30:00"]);
        edit(doc);
    })
}

#[test]
fn two_sides_rising_together_enter_the_first_that_may() {
    let calls = side("time >= 10:20:00", &["ce_short"]);
    let puts = side(
        "(time >= 09:50:00 and time < 10:00:00) or time >= 10:20:00",
        &["pe_short"],
    );
    let document = two_shorts(vec![calls, puts], |doc| {
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": 10 });
        doc["legs"][0]["reentry"] = json!({ "on": "stop_loss", "type": "re_cost", "max_count": 1 });
    });
    assert_eq!(
        run(&document, PUT_DAY, PUT_DAY),
        [
            entered((time!(09:50:01), time!(09:50)), 0, Sell, 10_780),
            row(
                PUT_DAY,
                (time!(10:05:01), time!(10:05)),
                0,
                Buy,
                12_300,
                StopLoss
            ),
            entered((time!(10:20:01), time!(10:20)), 0, Sell, 13_985),
            row(
                PUT_DAY,
                (time!(15:15:01), time!(15:15)),
                0,
                Buy,
                10_305,
                TimeExit
            ),
        ]
    );
}

#[test]
fn a_level_true_before_the_range_enters_only_after_it_falls_and_rises() {
    let document = two_shorts(
        vec![side(FALLING, &["pe_short"]), side(RISING, &["ce_short"])],
        |_| {},
    );
    assert_eq!(
        run(&document, PUT_DAY, PUT_DAY),
        [
            entered((time!(10:20:01), time!(10:20)), 1, Sell, 9_495),
            row(
                PUT_DAY,
                (time!(15:15:01), time!(15:15)),
                1,
                Buy,
                7_515,
                TimeExit
            ),
        ]
    );
}

#[test]
fn an_edge_met_while_another_side_s_leg_is_open_is_spent() {
    let document = shorts(|doc| doc["legs"][0]["risk"]["stop_loss"] = Value::Null);
    assert_eq!(
        run(&document, PUT_DAY, PUT_DAY),
        [
            entered((time!(09:50:01), time!(09:50)), 0, Sell, 10_780),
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

fn calls_from_ten_fifteen(edit: impl FnOnce(&mut Value)) -> Document {
    let falling = format!("{SPIKE} and {FALLING}");
    shorts(|doc| {
        doc["legs"][0]["risk"]["stop_loss"] = Value::Null;
        doc["entry"]["sides"][0]["expr"] = json!(falling);
        doc["timing"]["entry"]["between"] = json!(["10:15:00", "14:30:00"]);
        edit(doc);
    })
}

#[test]
fn an_overall_re_entry_re_enters_the_second_side_when_it_entered_last() {
    let document = calls_from_ten_fifteen(|doc| {
        doc["overall_risk"] = json!({
            "stop_loss": null, "target": { "type": "mtm", "value_paise": 40_000 },
            "trailing": null, "lock_and_trail": null, "check_on": { "type": "ltp" }
        });
        doc["overall_reentry"] = json!({ "on": "target", "type": "re_asap", "max_count": 1 });
    });
    assert_eq!(
        run(&document, PUT_DAY, PUT_DAY),
        [
            entered((time!(10:20:01), time!(10:20)), 1, Sell, 9_495),
            row(
                PUT_DAY,
                (time!(10:30:01), time!(10:30)),
                1,
                Buy,
                8_815,
                Target
            ),
            row(
                PUT_DAY,
                (time!(15:15), time!(10:30:01)),
                1,
                Sell,
                7_490,
                ReEntry
            ),
            row(
                PUT_DAY,
                (time!(15:15:01), time!(15:15)),
                1,
                Buy,
                7_515,
                TimeExit
            ),
        ]
    );
}

#[test]
fn a_held_day_keeps_the_side_that_entered_for_its_overall_re_entry() {
    let document = calls_from_ten_fifteen(|doc| {
        doc["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "15:15:00" });
        doc["timing"]["exit_time"] = Value::Null;
        doc["overall_risk"] = json!({
            "stop_loss": { "type": "mtm", "value_paise": -50_000 }, "target": null,
            "trailing": null, "lock_and_trail": null, "check_on": { "type": "ltp" }
        });
        doc["overall_reentry"] = json!({ "on": "stop_loss", "type": "re_asap", "max_count": 1 });
    });
    let rows = run(&document, PUT_DAY, CALL_DAY);
    assert_eq!(
        rows[..3],
        [
            entered((time!(10:20:01), time!(10:20)), 1, Sell, 9_495),
            row(
                CALL_DAY,
                (time!(09:50:01), time!(09:50)),
                1,
                Buy,
                10_700,
                OverallSl
            ),
            row(
                CALL_DAY,
                (time!(10:00), time!(09:50:01)),
                1,
                Sell,
                9_490,
                ReEntry
            ),
        ]
    );
    assert!(rows.iter().all(|row| row.2 == 1), "{rows:?}");
}

#[test]
fn a_condition_document_saved_before_sides_reads_back_and_runs_the_same() {
    let saved = condition(
        ["09:30:00", "14:20:00"],
        "time >= 11:42:16",
        1,
        &["time >= 13:05:43"],
        |_| {},
    );
    let written = serde_json::to_value(&saved).unwrap();
    assert_eq!(
        written["entry"],
        json!({ "type": "condition", "expr": "time >= 11:42:16", "max_entries": 1 })
    );
    let again = read_only(&written);
    assert_eq!(again, saved);
    assert_eq!(run_example(&again), run_example(&saved));
    assert_eq!(run_example(&saved).len(), 4);
}
