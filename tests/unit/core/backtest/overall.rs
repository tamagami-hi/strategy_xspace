#[path = "hybrid_stop.rs"]
mod hybrid_stop;

use crate::backtest::support::{Bench, edited, fields};
use crate::clock::unix_second;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason, Side};
use crate::results::table::read_table;
use crate::spec::document::Document;
use serde_json::{Value, json};
use std::path::Path;
use time::macros::{date, time};
use time::{Date, Time};

const DAY_1: Date = date!(2026 - 10 - 26);

type Row = (i64, i64, u16, Side, i64, FillReason);

fn ms(at: Time) -> i64 {
    unix_second(DAY_1, at) as i64 * 1000
}

fn fills_of(folder: &Path) -> Vec<Row> {
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    fills
        .iter()
        .map(|f| (f.ts, f.decision_ts, f.leg, f.side, f.fill_price, f.reason))
        .collect()
}

pub(super) fn events_of(folder: &Path, kind: &str) -> Vec<(i64, Value)> {
    let events: Vec<Event> = read_table(&folder.join(EVENTS_FILE)).unwrap();
    events
        .iter()
        .filter(|event| event.kind == kind)
        .map(|event| (event.ts, serde_json::from_str(&event.detail).unwrap()))
        .collect()
}

fn run(document: &Document) -> Vec<Row> {
    let bench = Bench::examples();
    let (folder, _) = bench.run(document, fields(DAY_1, DAY_1));
    fills_of(folder.path())
}

fn straddle(rules: Value) -> Document {
    edited(|doc| {
        for leg in 0..2 {
            doc["legs"][leg]["risk"]["stop_loss"] = Value::Null;
            doc["legs"][leg]["reentry"] = Value::Null;
        }
        doc["parameters"] = json!({});
        let mut risk = json!({ "stop_loss": null, "check_on": { "type": "ltp" } });
        for (key, value) in rules.as_object().unwrap() {
            risk[key] = value.clone();
        }
        doc["overall_risk"] = risk;
    })
}

fn both_bought_back(
    filled: Time,
    decided: Time,
    call: i64,
    put: i64,
    reason: FillReason,
) -> [Row; 2] {
    [
        (ms(filled), ms(decided), 0, Side::Buy, call, reason),
        (ms(filled), ms(decided), 1, Side::Buy, put, reason),
    ]
}

fn at_the_time_exit() -> [Row; 2] {
    both_bought_back(
        time!(15:15:01),
        time!(15:15),
        9_020,
        9_500,
        FillReason::TimeExit,
    )
}

#[test]
fn an_mtm_target_exits_every_leg_at_the_first_second_the_mtm_reaches_it() {
    let bench = Bench::examples();
    let document = straddle(json!({ "target": { "type": "mtm", "value_paise": 20_000 } }));
    let (folder, _) = bench.run(&document, fields(DAY_1, DAY_1));
    assert_eq!(
        fills_of(folder.path())[2..],
        both_bought_back(
            time!(13:05:43),
            time!(12:30),
            10_150,
            9_410,
            FillReason::Target
        )
    );
    assert_eq!(
        events_of(folder.path(), "overall_target"),
        [(ms(time!(12:30)), json!({ "mtm_paise": 21_125 }))]
    );
}

#[test]
fn a_premium_target_is_exact_on_the_combined_premium_at_entry() {
    let target =
        |value: f64| straddle(json!({ "target": { "type": "premium_pct", "value": value } }));
    assert_eq!(
        run(&target(1.63))[2..],
        both_bought_back(
            time!(13:05:43),
            time!(12:30),
            10_150,
            9_410,
            FillReason::Target
        )
    );
    assert_eq!(
        run(&target(1.64))[2..],
        both_bought_back(
            time!(15:15:01),
            time!(15:15),
            9_020,
            9_500,
            FillReason::Target
        )
    );
}

#[test]
fn a_premium_stop_is_the_same_percentage_as_a_loss() {
    let stop =
        |value: f64| straddle(json!({ "stop_loss": { "type": "premium_pct", "value": value } }));
    assert_eq!(
        run(&stop(15.0))[2..],
        both_bought_back(
            time!(14:00),
            time!(13:59:59),
            10_510,
            12_115,
            FillReason::OverallSl
        )
    );
    assert_eq!(run(&stop(15.1))[2..], at_the_time_exit());
}

#[test]
fn the_combined_premium_nets_a_bought_leg_against_a_sold_one() {
    let mut document = straddle(json!({ "target": { "type": "premium_pct", "value": 50 } }));
    document.legs[1].action = crate::spec::document::Action::Buy;
    let (filled, decided) = (ms(time!(09:24:13)), ms(time!(09:24:12)));
    assert_eq!(
        run(&document)[2..],
        [
            (filled, decided, 0, Side::Buy, 9_160, FillReason::Target),
            (filled, decided, 1, Side::Sell, 10_590, FillReason::Target),
        ]
    );
}

#[test]
fn trailing_moves_the_overall_stop_up_in_whole_steps_of_the_best_mtm() {
    let trailed = |y: i64| {
        straddle(json!({
            "stop_loss": { "type": "mtm", "value_paise": -210_000 },
            "trailing": { "x_paise": 5_000, "y_paise": y }
        }))
    };
    let bench = Bench::examples();
    let (folder, _) = bench.run(&trailed(4_100), fields(DAY_1, DAY_1));
    assert_eq!(
        fills_of(folder.path())[2..],
        both_bought_back(
            time!(14:00),
            time!(13:59:59),
            10_510,
            12_115,
            FillReason::OverallSl
        )
    );
    assert_eq!(
        events_of(folder.path(), "overall_trail"),
        [(ms(time!(13:59:59)), json!({ "mtm_paise": -193_765 }))]
    );
    assert_eq!(run(&trailed(4_000))[2..], at_the_time_exit());
}

#[test]
fn a_stop_moved_this_second_counts_from_the_next() {
    let document = straddle(json!({
        "stop_loss": { "type": "mtm", "value_paise": -200_000 },
        "trailing": { "x_paise": 1_000, "y_paise": 50_000 }
    }));
    assert_eq!(
        run(&document)[2..],
        both_bought_back(
            time!(09:24:14),
            time!(09:24:13),
            9_150,
            10_620,
            FillReason::OverallSl
        )
    );
}

#[test]
fn a_lock_keeps_its_profit_then_trails_in_steps_with_no_stop_of_its_own() {
    let locked = |lock_at: i64| {
        straddle(json!({
            "lock_and_trail": {
                "lock_at_paise": lock_at, "lock_profit_paise": 16_000,
                "trail_every_paise": 500, "trail_by_paise": 1_000
            }
        }))
    };
    assert_eq!(
        run(&locked(20_000))[2..],
        both_bought_back(
            time!(13:59:59),
            time!(13:05:45),
            10_710,
            12_120,
            FillReason::OverallSl
        )
    );
    assert_eq!(run(&locked(21_126))[2..], at_the_time_exit());
}

#[test]
fn a_daily_loss_limit_exits_everything_as_a_stop_and_a_profit_limit_as_a_target() {
    let bench = Bench::examples();
    let losing = straddle(json!({
        "daily_limits": { "max_loss_paise": 150_000, "max_profit_paise": null }
    }));
    let (folder, _) = bench.run(&losing, fields(DAY_1, DAY_1));
    assert_eq!(
        fills_of(folder.path())[2..],
        both_bought_back(
            time!(14:00),
            time!(13:59:59),
            10_510,
            12_115,
            FillReason::OverallSl
        )
    );
    assert_eq!(
        events_of(folder.path(), "daily_limit"),
        [(
            ms(time!(13:59:59)),
            json!({ "limit": "max_loss", "mtm_paise": -193_765 })
        )]
    );
    let winning = straddle(json!({
        "daily_limits": { "max_loss_paise": null, "max_profit_paise": 20_000 }
    }));
    assert_eq!(
        run(&winning)[2..],
        both_bought_back(
            time!(13:05:43),
            time!(12:30),
            10_150,
            9_410,
            FillReason::Target
        )
    );
}

#[test]
fn after_an_overall_exit_a_stopped_leg_s_waiting_re_entry_never_fires() {
    let document = edited(|doc| {
        doc["legs"][1]["risk"]["stop_loss"] = Value::Null;
        doc["legs"][1]["reentry"] = Value::Null;
        doc["overall_risk"] = json!({
            "stop_loss": null,
            "daily_limits": { "max_loss_paise": 100_000, "max_profit_paise": null },
            "check_on": { "type": "ltp" }
        });
    });
    assert_eq!(
        run(&document)[2..],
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
                ms(time!(13:05:44)),
                ms(time!(13:05:43)),
                1,
                Side::Buy,
                9_420,
                FillReason::OverallSl
            ),
        ]
    );
}

fn hybrid(base: i64, hard: i64) -> Document {
    straddle(json!({
        "hybrid_stop_loss": {
            "mode": "protect_profit", "activation_decay_percent": 1,
            "base_sl": base, "hard_sl": hard, "trail_down_with_profit": false
        }
    }))
}

#[test]
fn a_hybrid_stop_holds_at_its_base_until_the_premium_has_decayed() {
    let bench = Bench::examples();
    let (folder, _) = bench.run(&hybrid(1_310_000, 1_270_000), fields(DAY_1, DAY_1));
    assert_eq!(
        fills_of(folder.path())[2..],
        both_bought_back(
            time!(11:42:17),
            time!(11:42:16),
            12_690,
            7_600,
            FillReason::OverallSl
        )
    );
    assert_eq!(
        events_of(folder.path(), "hybrid_stop"),
        [(
            ms(time!(11:42:16)),
            json!({ "stop": "base", "premium_paise": 1_317_810 })
        )]
    );
}

#[test]
fn a_hybrid_stop_moves_to_its_hard_level_once_the_premium_has_decayed_and_stays_there() {
    let bench = Bench::examples();
    let (folder, _) = bench.run(&hybrid(1_400_000, 1_270_000), fields(DAY_1, DAY_1));
    assert_eq!(
        fills_of(folder.path())[2..],
        both_bought_back(
            time!(13:05:44),
            time!(13:05:43),
            10_150,
            9_420,
            FillReason::OverallSl
        )
    );
    assert_eq!(
        events_of(folder.path(), "hybrid_stop"),
        [(
            ms(time!(13:05:43)),
            json!({ "stop": "hard", "premium_paise": 1_270_165 })
        )]
    );
}

#[test]
fn an_overall_rule_on_a_candle_close_reads_the_closed_bars_never_the_crossing() {
    let document = straddle(json!({
        "target": { "type": "mtm", "value_paise": 20_000 },
        "check_on": { "type": "candle_close", "timeframe": "1m" }
    }));
    assert_eq!(
        run(&document)[2..],
        both_bought_back(
            time!(13:05:44),
            time!(13:05:43),
            10_150,
            9_420,
            FillReason::Target
        )
    );
}

#[test]
fn nothing_overall_fires_before_the_first_entry_has_filled() {
    let document = straddle(json!({ "stop_loss": { "type": "mtm", "value_paise": 0 } }));
    let rows = run(&document);
    assert_eq!(rows.len(), 4);
    assert_eq!(rows[0].5, FillReason::Entry);
    assert_eq!(
        rows[2..],
        both_bought_back(
            time!(09:24:12),
            time!(09:20:01),
            9_170,
            10_590,
            FillReason::OverallSl
        )
    );
}
