use super::leg_risk::{Row, bare, ms, pct, put_time_exit, run};
use crate::backtest::support::{Bench, fields};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FillReason, Side};
use crate::results::table::read_table;
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::macros::{date, time};

fn stopped_call(kind: &str) -> Document {
    bare(|doc| {
        doc["legs"][0]["risk"]["stop_loss"] = pct(25);
        doc["legs"][0]["reentry"] = json!({ "on": "stop_loss", "type": kind, "max_count": 1 });
    })
}

fn stopped_at_25_percent() -> Row {
    (
        ms(time!(11:42:18)),
        ms(time!(11:42:17)),
        0,
        Side::Buy,
        12_710,
        FillReason::StopLoss,
    )
}

fn asap_rows() -> [Row; 4] {
    [
        stopped_at_25_percent(),
        (
            ms(time!(12:30)),
            ms(time!(11:42:18)),
            0,
            Side::Sell,
            9_490,
            FillReason::ReEntry,
        ),
        put_time_exit(),
        (
            ms(time!(15:15:01)),
            ms(time!(15:15)),
            0,
            Side::Buy,
            7_520,
            FillReason::TimeExit,
        ),
    ]
}

#[test]
fn re_asap_re_resolves_the_strike_and_enters_at_the_second_the_leg_is_flat() {
    assert_eq!(run(&stopped_call("re_asap"))[2..], asap_rows());
}

#[test]
fn re_momentum_with_no_momentum_on_the_leg_behaves_as_re_asap() {
    assert_eq!(run(&stopped_call("re_momentum"))[2..], asap_rows());
}

#[test]
fn re_asap_reverse_takes_the_opposite_action_and_its_stop_turns_with_it() {
    let document = bare(|doc| {
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "points", "value_paise": 2_000 });
        doc["legs"][0]["reentry"] =
            json!({ "on": "stop_loss", "type": "re_asap_reverse", "max_count": 1 });
    });
    assert_eq!(
        run(&document)[2..],
        [
            (
                ms(time!(11:42:17)),
                ms(time!(11:42:16)),
                0,
                Side::Buy,
                12_690,
                FillReason::StopLoss
            ),
            (
                ms(time!(11:42:18)),
                ms(time!(11:42:17)),
                0,
                Side::Buy,
                11_210,
                FillReason::ReEntry
            ),
            (
                ms(time!(13:05:44)),
                ms(time!(13:05:43)),
                0,
                Side::Sell,
                8_620,
                FillReason::StopLoss
            ),
            put_time_exit(),
        ]
    );
}

#[test]
fn re_cost_reverse_waits_for_the_first_fill_then_enters_the_same_contract_the_other_way() {
    assert_eq!(
        run(&stopped_call("re_cost_reverse"))[2..],
        [
            stopped_at_25_percent(),
            (
                ms(time!(13:05:45)),
                ms(time!(13:05:44)),
                0,
                Side::Buy,
                10_140,
                FillReason::ReEntry
            ),
            put_time_exit(),
            (
                ms(time!(15:15:01)),
                ms(time!(15:15)),
                0,
                Side::Sell,
                9_000,
                FillReason::TimeExit
            ),
        ]
    );
}

fn momentum_call(kind: &str) -> Document {
    bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "09:24:30"] });
        doc["legs"][0]["momentum"] = json!({ "type": "points_down", "value": 10 });
        doc["legs"][0]["risk"]["stop_loss"] = pct(25);
        doc["legs"][0]["reentry"] = json!({ "on": "stop_loss", "type": kind, "max_count": 1 });
    })
}

fn momentum_start() -> [Row; 3] {
    [
        (
            ms(time!(09:20:01)),
            ms(time!(09:20)),
            1,
            Side::Sell,
            9_685,
            FillReason::Entry,
        ),
        (
            ms(time!(09:24:12)),
            ms(time!(09:20:01)),
            0,
            Side::Sell,
            9_140,
            FillReason::Entry,
        ),
        (
            ms(time!(11:42:17)),
            ms(time!(11:42:16)),
            0,
            Side::Buy,
            12_690,
            FillReason::StopLoss,
        ),
    ]
}

#[test]
fn re_momentum_re_resolves_notes_the_new_strike_s_price_and_waits_for_the_move_afresh() {
    let rows = run(&momentum_call("re_momentum"));
    assert_eq!(rows[..3], momentum_start());
    assert_eq!(
        rows[3..],
        [
            (
                ms(time!(13:05:43)),
                ms(time!(12:30)),
                0,
                Side::Sell,
                8_630,
                FillReason::ReEntry
            ),
            put_time_exit(),
            (
                ms(time!(15:15:01)),
                ms(time!(15:15)),
                0,
                Side::Buy,
                7_520,
                FillReason::TimeExit
            ),
        ]
    );
}

#[test]
fn re_momentum_reverse_enters_the_other_way_once_the_move_has_come() {
    let rows = run(&momentum_call("re_momentum_reverse"));
    assert_eq!(rows[..3], momentum_start());
    assert_eq!(
        rows[3..],
        [
            (
                ms(time!(13:05:43)),
                ms(time!(12:30)),
                0,
                Side::Buy,
                8_650,
                FillReason::ReEntry
            ),
            put_time_exit(),
            (
                ms(time!(15:15:01)),
                ms(time!(15:15)),
                0,
                Side::Sell,
                7_500,
                FillReason::TimeExit
            ),
        ]
    );
}

#[test]
fn a_target_arms_a_re_entry_on_target_and_the_new_strike_keeps_the_same_premium_target() {
    let document = bare(|doc| {
        doc["legs"][1]["risk"]["target"] = json!({ "type": "premium", "level_paise": 8_000 });
        doc["legs"][1]["reentry"] = json!({ "on": "target", "type": "re_asap", "max_count": 1 });
    });
    assert_eq!(
        run(&document)[2..],
        [
            (
                ms(time!(11:42:17)),
                ms(time!(11:42:16)),
                1,
                Side::Buy,
                7_600,
                FillReason::Target
            ),
            (
                ms(time!(11:42:18)),
                ms(time!(11:42:17)),
                1,
                Side::Sell,
                9_070,
                FillReason::ReEntry
            ),
            (
                ms(time!(15:15:01)),
                ms(time!(15:15)),
                0,
                Side::Buy,
                9_020,
                FillReason::TimeExit
            ),
            (
                ms(time!(15:15:01)),
                ms(time!(15:15)),
                1,
                Side::Buy,
                11_000,
                FillReason::TimeExit
            ),
        ]
    );
}

#[test]
fn no_re_entry_is_decided_after_no_reentry_after() {
    let mut json_doc = stopped_call("re_asap");
    let early = bare(|doc| {
        doc["timing"]["no_reentry_after"] = Value::from("11:00:00");
    });
    json_doc.timing.no_reentry_after = early.timing.no_reentry_after;
    assert_eq!(
        run(&json_doc)[2..],
        [stopped_at_25_percent(), put_time_exit()]
    );
}

#[test]
fn a_re_entry_whose_rule_finds_no_strike_is_given_up_and_says_why_once() {
    let document = bare(|doc| {
        doc["legs"][0]["strike"] =
            json!({ "type": "premium_range", "lower_paise": 10_100, "upper_paise": 10_200 });
        doc["legs"][0]["risk"]["stop_loss"] = pct(25);
        doc["legs"][0]["reentry"] = json!({ "on": "stop_loss", "type": "re_asap", "max_count": 1 });
    });
    let bench = Bench::examples();
    let day = date!(2026 - 10 - 26);
    let (folder, _) = bench.run(&document, fields(day, day));
    let rows = super::leg_risk::fills_of(folder.path());
    assert_eq!(rows[2..], [stopped_at_25_percent(), put_time_exit()]);
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let unresolved: Vec<(i64, &str)> = events
        .iter()
        .filter(|event| event.kind == "unresolved_leg")
        .map(|event| (event.ts, event.detail.as_str()))
        .collect();
    assert_eq!(
        unresolved,
        [(ms(time!(11:42:18)), r#"{"reason":"no_strike"}"#)]
    );
}
