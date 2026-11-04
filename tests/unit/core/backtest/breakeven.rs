use super::leg_risk::{DAY_1, bare, fills_of, ms, pct, put_time_exit, run};
use crate::backtest::support::{Bench, fields};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FillReason, Side};
use crate::results::table::read_table;
use crate::spec::document::Document;
use serde_json::json;
use time::macros::time;

fn stopped_call_with_a_bare_put(mode: &str) -> Document {
    bare(|doc| {
        doc["legs"][0]["risk"]["stop_loss"] = pct(25);
        doc["leg_settings"]["trail_to_breakeven"] = json!({ "mode": mode });
    })
}

#[test]
fn all_legs_gives_a_leg_with_no_stop_one_at_its_entry_fill_when_another_stop_is_hit() {
    let rows = run(&stopped_call_with_a_bare_put("all_legs"));
    assert_eq!(
        rows[2..],
        [
            (
                ms(time!(11:42:18)),
                ms(time!(11:42:17)),
                0,
                Side::Buy,
                12_710,
                FillReason::StopLoss
            ),
            (
                ms(time!(14:00)),
                ms(time!(13:59:59)),
                1,
                Side::Buy,
                12_115,
                FillReason::Trail
            ),
        ]
    );
}

#[test]
fn sl_legs_only_leaves_a_leg_with_no_stop_alone() {
    let rows = run(&stopped_call_with_a_bare_put("sl_legs_only"));
    assert_eq!(rows[3], put_time_exit());
}

fn stops_on_both(first_side: &str, second_side: &str, first: i64, second: i64) -> Document {
    bare(|doc| {
        doc["legs"][0]["instrument"]["side"] = json!(first_side);
        doc["legs"][1]["instrument"]["side"] = json!(second_side);
        doc["legs"][0]["risk"]["stop_loss"] = pct(first);
        doc["legs"][1]["risk"]["stop_loss"] = pct(second);
        doc["leg_settings"]["trail_to_breakeven"] = json!({ "mode": "sl_legs_only" });
    })
}

#[test]
fn the_move_to_breakeven_reaches_a_later_leg_in_the_same_second() {
    let rows = run(&stops_on_both("PE", "CE", 25, 30));
    assert_eq!(
        rows[2..],
        [
            (
                ms(time!(14:00:01)),
                ms(time!(14:00)),
                0,
                Side::Buy,
                12_120,
                FillReason::StopLoss
            ),
            (
                ms(time!(14:00:01)),
                ms(time!(14:00)),
                1,
                Side::Buy,
                10_490,
                FillReason::Trail
            ),
        ]
    );
}

#[test]
fn the_move_to_breakeven_reaches_an_earlier_leg_from_the_next_second() {
    let rows = run(&stops_on_both("CE", "PE", 30, 25));
    assert_eq!(
        rows[2..],
        [
            (
                ms(time!(14:00:01)),
                ms(time!(14:00)),
                1,
                Side::Buy,
                12_120,
                FillReason::StopLoss
            ),
            (
                ms(time!(14:10)),
                ms(time!(14:00:01)),
                0,
                Side::Buy,
                10_310,
                FillReason::Trail
            ),
        ]
    );
}

#[test]
fn a_target_moves_no_stop_to_breakeven() {
    let document = bare(|doc| {
        doc["legs"][0]["risk"]["target"] = json!({ "type": "premium", "level_paise": 9_154 });
        doc["leg_settings"]["trail_to_breakeven"] = json!({ "mode": "all_legs" });
    });
    let bench = Bench::examples();
    let (folder, _) = bench.run(&document, fields(DAY_1, DAY_1));
    let rows = fills_of(folder.path());
    assert_eq!(rows[3], put_time_exit());
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    assert!(
        events
            .iter()
            .all(|event| event.kind != "trail_to_breakeven")
    );
}
