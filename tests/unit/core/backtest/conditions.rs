use super::leg_risk::{Row, bare, ms, run};
use crate::results::fills::{FillReason, Side};
use crate::spec::document::Document;
use serde_json::{Value, json};
use time::Time;
use time::macros::time;

const WINDOW: [&str; 2] = ["09:30:00", "14:20:00"];

pub(super) fn condition(
    window: [&str; 2],
    expr: &str,
    most: u32,
    exits: &[&str],
    edit: impl FnOnce(&mut Value),
) -> Document {
    bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": window });
        doc["entry"] = json!({ "type": "condition", "expr": expr, "max_entries": most });
        let exits: Vec<Value> = exits
            .iter()
            .map(|expr| json!({ "expr": expr, "exit": "all" }))
            .collect();
        doc["exit_conditions"] = Value::Array(exits);
        edit(doc);
    })
}

pub(super) fn decided(rows: &[Row], reason: FillReason) -> Vec<(i64, i64, u16)> {
    rows.iter()
        .filter(|row| row.5 == reason)
        .map(|row| (row.1, row.0, row.2))
        .collect()
}

fn both(at: Time, filled: Time) -> Vec<(i64, i64, u16)> {
    vec![(ms(at), ms(filled), 0), (ms(at), ms(filled), 1)]
}

#[test]
fn a_condition_enters_every_leg_at_the_first_second_it_holds_in_the_range() {
    let rows = run(&condition(WINDOW, "time >= 11:42:16", 1, &[], |_| {}));
    assert_eq!(
        decided(&rows, FillReason::Entry),
        both(time!(11:42:16), time!(11:42:17))
    );
    assert_eq!(
        decided(&rows, FillReason::TimeExit),
        both(time!(15:15), time!(15:15:01))
    );
    let sold = rows.iter().filter(|row| row.5 == FillReason::Entry);
    assert!(sold.into_iter().all(|row| row.3 == Side::Sell));
}

#[test]
fn a_level_already_true_before_the_range_has_no_rising_edge_in_it() {
    let rows = run(&condition(WINDOW, "time >= 09:20:00", 1, &[], |_| {}));
    assert!(rows.is_empty(), "{rows:?}");
}

#[test]
fn a_level_that_falls_and_rises_again_enters_on_the_rise() {
    let level = "time < 09:40:00 or time >= 11:42:16";
    let rows = run(&condition(WINDOW, level, 1, &[], |_| {}));
    assert_eq!(
        decided(&rows, FillReason::Entry),
        both(time!(11:42:16), time!(11:42:17))
    );
}

#[test]
fn a_level_true_at_the_day_s_first_second_has_risen_there() {
    let window = ["09:15:00", "14:20:00"];
    let rows = run(&condition(window, "time >= 09:15:00", 1, &[], |_| {}));
    let entries = decided(&rows, FillReason::Entry);
    assert_eq!(entries[0].0, ms(time!(09:15)));
}

#[test]
fn a_level_that_stays_true_does_not_enter_again_after_its_exit() {
    let exit = "time >= 11:42:16";
    let rows = run(&condition(WINDOW, "time >= 09:45:00", 3, &[exit], |_| {}));
    assert_eq!(
        decided(&rows, FillReason::Entry),
        both(time!(09:45), time!(09:45:01))
    );
    assert_eq!(
        decided(&rows, FillReason::Signal),
        both(time!(11:42:16), time!(11:42:17))
    );
    assert_eq!(rows.len(), 4);
}

#[test]
fn each_rising_edge_enters_again_until_max_entries_is_spent() {
    let entry = "(time >= 09:45:00 and time < 11:00:00) or (time >= 13:05:43 and time < 13:10:00) \
                 or time >= 14:10:00";
    let exit = "(time >= 11:42:16 and time < 12:00:00) or (time >= 13:59:59 and time < 14:00:01)";
    let rows = run(&condition(WINDOW, entry, 2, &[exit], |_| {}));
    let mut wanted = both(time!(09:45), time!(09:45:01));
    wanted.extend(both(time!(13:05:43), time!(13:05:44)));
    assert_eq!(decided(&rows, FillReason::Entry), wanted);
    let mut exits = both(time!(11:42:16), time!(11:42:17));
    exits.extend(both(time!(13:59:59), time!(14:00)));
    assert_eq!(decided(&rows, FillReason::Signal), exits);
}

#[test]
fn a_rising_edge_past_the_range_s_end_enters_nothing() {
    let rows = run(&condition(WINDOW, "time >= 14:30:00", 1, &[], |_| {}));
    assert!(rows.is_empty(), "{rows:?}");
}

#[test]
fn an_unknown_condition_is_not_true() {
    let unknown = "time >= 11:00:00 and leg(\"ce_short\").premium > 0";
    let rows = run(&condition(WINDOW, unknown, 1, &[], |_| {}));
    assert!(rows.is_empty(), "{rows:?}");
}

#[test]
fn an_exit_condition_reads_the_open_leg_after_its_fill() {
    let exit = "leg(\"ce_short\").premium > 0";
    let rows = run(&condition(WINDOW, "time >= 11:42:16", 1, &[exit], |_| {}));
    assert_eq!(
        decided(&rows, FillReason::Signal),
        both(time!(11:42:17), time!(11:42:18))
    );
}

#[test]
fn the_combined_premium_and_the_mtm_are_known_only_while_a_leg_is_open() {
    for exit in ["combined_premium > 0", "mtm <= 0 or mtm > 0"] {
        let rows = run(&condition(WINDOW, "time >= 11:42:16", 1, &[exit], |_| {}));
        assert_eq!(
            decided(&rows, FillReason::Signal),
            both(time!(11:42:17), time!(11:42:18)),
            "{exit}"
        );
    }
    let entry = "combined_premium > 0";
    assert!(run(&condition(WINDOW, entry, 1, &[], |_| {})).is_empty());
}

#[test]
fn a_parameter_reaches_inside_the_expression() {
    let document = condition(WINDOW, "time >= param(\"start\")", 1, &[], |doc| {
        doc["parameters"] = json!({ "start": { "value": "11:42:16", "sweep": null } });
    });
    assert_eq!(
        decided(&run(&document), FillReason::Entry),
        both(time!(11:42:16), time!(11:42:17))
    );
}

#[test]
fn an_at_time_entry_is_closed_by_an_exit_condition_too() {
    let document = bare(|doc| {
        doc["exit_conditions"] = json!([{ "expr": "time >= 11:42:16", "exit": "all" }]);
    });
    let rows = run(&document);
    assert_eq!(
        decided(&rows, FillReason::Signal),
        both(time!(11:42:16), time!(11:42:17))
    );
    assert_eq!(decided(&rows, FillReason::TimeExit), []);
}

fn levelled(key: &str, level: Value) -> Document {
    bare(|doc| doc["legs"][0]["risk"][key] = level)
}

#[test]
fn a_stop_from_an_expression_is_fixed_at_the_entry_decision() {
    let expression = json!({ "type": "expr_at_entry", "expr": "spot * 0.0001", "as": "points" });
    let rows = run(&levelled("stop_loss", expression));
    let points = json!({ "type": "points", "value_paise": 250 });
    assert_eq!(rows, run(&levelled("stop_loss", points)));
    assert_eq!(decided(&rows, FillReason::StopLoss).len(), 1);
}

#[test]
fn a_target_from_an_expression_reads_the_same_way() {
    let expression = json!({ "type": "expr_at_entry", "expr": "spot * 0.0001", "as": "points" });
    let rows = run(&levelled("target", expression));
    let points = json!({ "type": "points", "value_paise": 250 });
    assert_eq!(rows, run(&levelled("target", points)));
    assert_eq!(decided(&rows, FillReason::Target).len(), 1);
}

fn unknown_level(on_unresolved: &str) -> Document {
    let unknown = "sma(bar(spot, \"1m\").close, 500)";
    let level = json!({ "type": "expr_at_entry", "expr": unknown, "as": "points" });
    bare(|doc| {
        doc["legs"][0]["risk"]["stop_loss"] = level;
        doc["on_unresolved_leg"] = json!(on_unresolved);
    })
}

#[test]
fn a_level_unknown_at_the_entry_skips_the_day_under_skip_day() {
    let rows = run(&unknown_level("skip_day"));
    assert!(rows.is_empty(), "{rows:?}");
}

#[test]
fn a_level_unknown_at_the_entry_leaves_out_its_leg_alone_under_skip_leg() {
    let rows = run(&unknown_level("skip_leg"));
    let legs: Vec<u16> = decided(&rows, FillReason::Entry)
        .iter()
        .map(|row| row.2)
        .collect();
    assert_eq!(legs, [1]);
}

#[test]
fn an_entry_that_resolves_no_leg_under_skip_leg_leaves_max_entries_for_the_next_rise() {
    let warming = json!({
        "type": "expr_at_entry",
        "expr": "sma(bar(spot, \"1m\").close, 30) - sma(bar(spot, \"1m\").close, 30) + 100",
        "as": "points"
    });
    let twice = "(time >= 09:20:00 and time < 09:30:00) or time >= 11:42:16";
    let document = condition(["09:15:00", "14:20:00"], twice, 1, &[], |doc| {
        doc["on_unresolved_leg"] = json!("skip_leg");
        for leg in 0..2 {
            doc["legs"][leg]["risk"]["stop_loss"] = warming.clone();
        }
    });
    let rows = run(&document);
    assert_eq!(
        decided(&rows, FillReason::Entry),
        both(time!(11:42:16), time!(11:42:17))
    );
}
