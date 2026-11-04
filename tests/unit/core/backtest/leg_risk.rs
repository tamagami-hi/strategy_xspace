use crate::backtest::support::{Bench, edited, fields};
use crate::clock::unix_second;
use crate::results::fills::{FILLS_FILE, Fill, FillReason, Side};
use crate::results::table::read_table;
use crate::spec::document::Document;
use serde_json::{Value, json};
use std::path::Path;
use time::macros::{date, time};
use time::{Date, Time};

pub(super) const DAY_1: Date = date!(2026 - 10 - 26);

pub(super) type Row = (i64, i64, u16, Side, i64, FillReason);

pub(super) fn ms(at: Time) -> i64 {
    unix_second(DAY_1, at) as i64 * 1000
}

pub(super) fn fills_of(folder: &Path) -> Vec<Row> {
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    fills
        .iter()
        .map(|f| (f.ts, f.decision_ts, f.leg, f.side, f.fill_price, f.reason))
        .collect()
}

pub(super) fn run(document: &Document) -> Vec<Row> {
    let bench = Bench::examples();
    let (folder, _) = bench.run(document, fields(DAY_1, DAY_1));
    fills_of(folder.path())
}

pub(super) fn bare(edit: impl FnOnce(&mut Value)) -> Document {
    edited(|doc| {
        for leg in 0..2 {
            doc["legs"][leg]["risk"]["stop_loss"] = Value::Null;
            doc["legs"][leg]["reentry"] = Value::Null;
        }
        doc["overall_risk"] = Value::Null;
        doc["parameters"] = json!({});
        edit(doc);
    })
}

fn points(value: i64) -> Value {
    json!({ "type": "points", "value_paise": value })
}

pub(super) fn pct(value: i64) -> Value {
    json!({ "type": "pct", "value": value })
}

fn sold_call_entry() -> Row {
    let at = ms(time!(09:20:01));
    (
        at,
        ms(time!(09:20)),
        0,
        Side::Sell,
        10_140,
        FillReason::Entry,
    )
}

fn sold_put_entry() -> Row {
    let at = ms(time!(09:20:01));
    (
        at,
        ms(time!(09:20)),
        1,
        Side::Sell,
        9_685,
        FillReason::Entry,
    )
}

pub(super) fn put_time_exit() -> Row {
    let at = ms(time!(15:15:01));
    (
        at,
        ms(time!(15:15)),
        1,
        Side::Buy,
        9_500,
        FillReason::TimeExit,
    )
}

fn call_time_exit() -> Row {
    let at = ms(time!(15:15:01));
    (
        at,
        ms(time!(15:15)),
        0,
        Side::Buy,
        9_020,
        FillReason::TimeExit,
    )
}

#[test]
fn a_premium_stop_and_target_are_absolute_prices_on_the_leg_s_side() {
    let document = bare(|doc| {
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "premium", "level_paise": 12_000 });
        doc["legs"][1]["risk"]["target"] = json!({ "type": "premium", "level_paise": 8_000 });
    });
    let decided = ms(time!(11:42:16));
    let filled = ms(time!(11:42:17));
    assert_eq!(
        run(&document),
        [
            sold_call_entry(),
            sold_put_entry(),
            (filled, decided, 0, Side::Buy, 12_690, FillReason::StopLoss),
            (filled, decided, 1, Side::Buy, 7_600, FillReason::Target),
        ]
    );
}

#[test]
fn a_premium_stop_on_a_bought_leg_is_below_it_and_its_target_above() {
    let document = bare(|doc| {
        doc["legs"][0]["action"] = json!("buy");
        doc["legs"][0]["risk"]["target"] = json!({ "type": "premium", "level_paise": 12_000 });
        doc["legs"][1]["action"] = json!("buy");
        doc["legs"][1]["risk"]["stop_loss"] = json!({ "type": "premium", "level_paise": 9_000 });
    });
    let rows = run(&document);
    let (at, decided) = (ms(time!(09:20:01)), ms(time!(09:20)));
    assert_eq!(
        rows,
        [
            (at, decided, 0, Side::Buy, 10_160, FillReason::Entry),
            (at, decided, 1, Side::Buy, 9_700, FillReason::Entry),
            (
                ms(time!(11:42:17)),
                ms(time!(11:42:16)),
                0,
                Side::Sell,
                12_660,
                FillReason::Target
            ),
            (
                ms(time!(11:42:17)),
                ms(time!(11:42:16)),
                1,
                Side::Sell,
                7_580,
                FillReason::StopLoss
            ),
        ]
    );
}

fn trailed_call(x: Value, y: Value) -> Document {
    bare(|doc| {
        let risk = &mut doc["legs"][0]["risk"];
        risk["stop_loss"] = points(3_000);
        risk["trailing"] = json!({ "x": x, "y": y });
    })
}

#[test]
fn trailing_moves_a_sold_leg_s_stop_down_in_whole_steps_of_its_best_move() {
    let document = trailed_call(points(900), points(500));
    assert_eq!(
        run(&document),
        [
            sold_call_entry(),
            sold_put_entry(),
            (
                ms(time!(11:42:17)),
                ms(time!(11:42:16)),
                0,
                Side::Buy,
                12_690,
                FillReason::Trail
            ),
            put_time_exit(),
        ]
    );
}

#[test]
fn without_a_whole_step_the_stop_stays_where_it_began() {
    let document = trailed_call(points(1_001), points(500));
    assert_eq!(
        run(&document),
        [
            sold_call_entry(),
            sold_put_entry(),
            call_time_exit(),
            put_time_exit(),
        ]
    );
}

#[test]
fn a_stop_moved_at_step_three_counts_from_the_next_second_never_the_same_one() {
    let document = trailed_call(points(900), points(4_500));
    let rows = run(&document);
    assert_eq!(
        rows[2],
        (
            ms(time!(09:24:14)),
            ms(time!(09:24:13)),
            0,
            Side::Buy,
            9_150,
            FillReason::Trail
        )
    );
}

#[test]
fn trailing_a_bought_leg_counts_percentages_of_its_entry_fill_and_never_loosens() {
    let document = bare(|doc| {
        doc["legs"][0]["action"] = json!("buy");
        let risk = &mut doc["legs"][0]["risk"];
        risk["stop_loss"] = pct(20);
        risk["trailing"] = json!({ "x": pct(10), "y": pct(15) });
        doc["legs"][1]["action"] = json!("buy");
    });
    let rows = run(&document);
    assert_eq!(
        rows[2],
        (
            ms(time!(13:05:43)),
            ms(time!(12:30)),
            0,
            Side::Sell,
            10_130,
            FillReason::Trail
        )
    );
}

#[test]
fn trailing_counts_only_after_its_delay_with_the_best_move_kept_from_the_entry() {
    let delayed = |wait: &str| {
        bare(|doc| {
            let risk = &mut doc["legs"][0]["risk"];
            risk["stop_loss"] = points(3_000);
            risk["trailing"] = json!({ "x": points(900), "y": points(500) });
            risk["timed_trailing"] = json!({ "start_after": wait });
        })
    };
    assert_eq!(
        run(&delayed("3h")),
        [
            sold_call_entry(),
            sold_put_entry(),
            call_time_exit(),
            put_time_exit(),
        ]
    );
    assert_eq!(
        run(&delayed("2h"))[2],
        (
            ms(time!(11:42:18)),
            ms(time!(11:42:17)),
            0,
            Side::Buy,
            12_710,
            FillReason::Trail
        )
    );
}

#[test]
fn a_lock_on_a_sold_leg_with_no_stop_locks_its_profit_then_trails_in_steps() {
    let locked_at = |lock_at: i64| {
        bare(|doc| {
            doc["legs"][0]["risk"]["lock_and_trail"] = json!({
                "lock_at_paise": lock_at, "lock_profit_paise": 600,
                "trail_every_paise": 50, "trail_by_paise": 20
            });
        })
    };
    assert_eq!(
        run(&locked_at(900))[2],
        (
            ms(time!(09:45:01)),
            ms(time!(09:45)),
            0,
            Side::Buy,
            9_530,
            FillReason::Trail
        )
    );
    assert_eq!(run(&locked_at(1_001))[2], call_time_exit());
}

#[test]
fn a_lock_on_a_bought_leg_sits_above_its_entry_and_never_comes_back_down() {
    let document = bare(|doc| {
        doc["legs"][0]["action"] = json!("buy");
        doc["legs"][0]["risk"]["lock_and_trail"] = json!({
            "lock_at_paise": 2_000, "lock_profit_paise": 500,
            "trail_every_paise": 100, "trail_by_paise": 200
        });
        doc["legs"][1]["action"] = json!("buy");
    });
    assert_eq!(
        run(&document)[2],
        (
            ms(time!(13:05:43)),
            ms(time!(12:30)),
            0,
            Side::Sell,
            10_130,
            FillReason::Trail
        )
    );
}
