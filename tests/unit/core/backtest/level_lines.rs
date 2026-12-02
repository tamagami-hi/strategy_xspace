use super::tests::{Recorded, at, bare, day_run, paise, recorded};
use super::{LevelChart, LevelMark, LevelRole};
use crate::expr::Anchor;
use crate::results::fills::FillReason;
use serde_json::{Value, json};
use time::macros::time;

const SPOTS: [(time::Time, f64); 24] = [
    (time!(09:15:00), 2_498_200.0),
    (time!(09:20:00), 2_498_735.0),
    (time!(09:20:01), 2_498_640.0),
    (time!(09:24:12), 2_496_000.0),
    (time!(09:24:13), 2_495_900.0),
    (time!(09:24:14), 2_495_850.0),
    (time!(09:45:00), 2_497_000.0),
    (time!(09:45:01), 2_497_050.0),
    (time!(11:42:16), 2_507_000.0),
    (time!(11:42:17), 2_507_050.0),
    (time!(11:42:18), 2_507_100.0),
    (time!(12:30:00), 2_503_000.0),
    (time!(13:05:43), 2_499_500.0),
    (time!(13:05:44), 2_499_400.0),
    (time!(13:05:45), 2_499_350.0),
    (time!(13:59:59), 2_492_000.0),
    (time!(14:00:00), 2_491_950.0),
    (time!(14:00:01), 2_491_900.0),
    (time!(14:10:00), 2_494_000.0),
    (time!(14:30:00), 2_497_500.0),
    (time!(14:31:00), 2_497_700.0),
    (time!(15:15:00), 2_498_500.0),
    (time!(15:15:01), 2_498_520.0),
    (time!(15:29:59), 2_498_900.0),
];

fn close_of_bar_closed_by(second: u64) -> Option<f64> {
    let end = second - second % 60;
    let mut earlier = SPOTS.iter().filter(|(clock, _)| at(*clock) <= end);
    earlier.next_back().map(|(_, spot)| *spot)
}

const CROSSING: &str = r#"straddle("atm") crosses_above 1.02 * ema(straddle("atm"), 3)"#;

fn exiting_on(expr: &str) -> crate::spec::document::Document {
    bare(|doc| {
        doc["exit_conditions"] = json!([{ "expr": expr, "exit": "all" }]);
    })
}

fn line(found: &Recorded, key: &str, clock: time::Time) -> Option<f64> {
    found.line_at(key, clock)
}

fn rounded(value: Option<f64>) -> Option<f64> {
    value.map(|value| (value * 10_000.0).round() / 10_000.0)
}

#[test]
fn the_trailing_line_crosses_at_13_59_59_and_the_exit_is_marked_there() {
    let found = recorded(&exiting_on(CROSSING));
    let key = "exit:0:0:right";
    assert_eq!(line(&found, key, time!(09:20:00)), None);
    assert_eq!(rounded(line(&found, key, time!(09:20:01))), Some(20_321.8));
    assert_eq!(
        rounded(line(&found, key, time!(13:05:45))),
        Some(19_977.755_2)
    );
    assert_eq!(
        rounded(line(&found, key, time!(13:59:59))),
        Some(21_619.937_6)
    );
    assert!(found.def(key).is_some());
    assert!(found.def("exit:0:0:left").is_none());
    let def = found.def(key).unwrap();
    assert_eq!(def.role, LevelRole::TrailingLine);
    assert_eq!(def.chart, LevelChart::Anchor(Anchor::AtmStraddle));
    assert_eq!(def.label, r#"1.02 * ema(straddle("atm"), 3)"#);
    assert_eq!(
        found.marks(),
        [(at(time!(13:59:59)), LevelMark::Exit { index: 0 })]
    );
    let exits = found.exits();
    assert_eq!(
        exits,
        [
            (at(time!(14:00:00)), 0, 10_510, FillReason::Signal),
            (at(time!(14:00:00)), 1, 12_115, FillReason::Signal),
        ]
    );
}

#[test]
fn the_trailing_line_is_live_only_while_a_leg_is_open() {
    let found = recorded(&exiting_on(CROSSING));
    assert_eq!(
        found.steps("exit:0:0:live"),
        [
            (at(time!(09:15:00)), Some(0)),
            (at(time!(09:20:01)), Some(1)),
            (at(time!(14:00:00)), Some(0)),
        ]
    );
    assert_eq!(
        found.steps("exit:0:0:holds"),
        [
            (at(time!(09:24:12)), Some(0)),
            (at(time!(13:59:59)), Some(1)),
            (at(time!(14:00:00)), Some(0)),
        ]
    );
}

#[test]
fn in_the_tier_exit_the_shorter_line_is_live_only_once_mtm_reaches_the_lock() {
    let tier = concat!(
        r#"straddle("atm") crosses_above 1.02 * ema(straddle("atm"), 3300)"#,
        r#" or (mtm >= param("lock") and "#,
        r#"straddle("atm") crosses_above 1.02 * ema(straddle("atm"), 780))"#
    );
    let document = bare(|doc| {
        doc["parameters"] = json!({ "lock": { "value": 50 } });
        doc["exit_conditions"] = json!([{ "expr": tier, "exit": "all" }]);
    });
    let found = recorded(&document);
    assert_eq!(
        found.steps("exit:0:2:live"),
        [
            (at(time!(09:15:00)), Some(0)),
            (at(time!(09:24:12)), Some(1)),
            (at(time!(09:24:13)), Some(0)),
            (at(time!(12:30:00)), Some(1)),
            (at(time!(13:59:59)), Some(0)),
            (at(time!(14:30:00)), Some(1)),
            (at(time!(15:15:01)), Some(0)),
        ]
    );
    assert_eq!(
        found.steps("exit:0:0:live")[1],
        (at(time!(09:20:01)), Some(1))
    );
    let lock = found.def("exit:0:1:right").unwrap();
    assert_eq!(lock.role, LevelRole::Level);
    assert_eq!(lock.chart, LevelChart::StrategyMtm);
}

#[test]
fn a_bar_operand_is_recorded_only_when_its_bar_closes() {
    let found = recorded(&exiting_on(r#"bar(spot, "1m").close < 1"#));
    let key = "exit:0:0:left";
    let known: Vec<(u64, f64)> = found.line(key);
    assert!(!known.is_empty());
    assert!(known.len() < found.levels.seconds.len());
    assert_eq!(line(&found, key, time!(09:15:00)), None);
    for (second, close) in known {
        let spot = close_of_bar_closed_by(second);
        assert_eq!(Some(close), spot, "{second}");
    }
    let level = found.line("exit:0:0:right");
    assert_eq!(level, [(at(time!(09:15:00)), 100.0)]);
}

#[test]
fn a_remembered_value_is_drawn_on_the_chart_of_the_value_it_keeps() {
    let kept = "spot crosses_above last_when(spot < 24970, spot, 30m)";
    let found = recorded(&exiting_on(kept));
    let key = "exit:0:0:right";
    let def = found.def(key).unwrap();
    assert_eq!(def.chart, LevelChart::Anchor(Anchor::Spot));
    assert_eq!(def.label, "last_when(spot < 24970, spot, 30m)");
    assert_eq!(line(&found, key, time!(09:24:12)), None);
    assert_eq!(line(&found, key, time!(09:24:13)), Some(2_496_000.0));
    assert_eq!(line(&found, key, time!(09:24:14)), Some(2_495_900.0));
    assert_eq!(line(&found, key, time!(09:45:01)), Some(2_495_850.0));
    assert_eq!(line(&found, key, time!(11:42:16)), None);
}

#[test]
fn a_comparison_without_one_anchor_is_a_chart_of_its_own() {
    let found = recorded(&exiting_on("rsi(spot, 14) < 30"));
    let def = found.def("exit:0:0:left").unwrap();
    assert_eq!(def.chart, LevelChart::Condition("exit:0:0".into()));
    let timed = recorded(&exiting_on("time > 10:00:00"));
    assert!(timed.def("exit:0:0:left").is_none());
    assert!(timed.def("exit:0:0:holds").is_some());
}

fn breakout(stop: Value) -> crate::spec::document::Document {
    bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:30:00", "14:20:00"] });
        doc["entry"] = json!({
            "type": "range_breakout", "kind": "intraday", "source": "spot",
            "range_start": "09:15:00", "range_end": "09:30:00",
            "breakout": "either", "buffer": { "type": "points", "value_paise": 500 },
            "on_high": { "open": ["ce_short"] }, "on_low": { "open": ["pe_short"] },
            "stop_loss_at_range": stop, "check_on": { "type": "ltp" }
        });
    })
}

#[test]
fn a_breakout_draws_its_range_forming_then_its_triggers_and_marks_its_second() {
    let found = recorded(&breakout(json!("opposite_end")));
    let fired = at(time!(11:42:16));
    assert_eq!(
        found.steps("range:high"),
        [
            (at(time!(09:15:00)), paise(2_498_200)),
            (at(time!(09:20:00)), paise(2_498_735)),
            (fired, None),
        ]
    );
    assert_eq!(
        found.steps("range:low"),
        [
            (at(time!(09:15:00)), paise(2_498_200)),
            (at(time!(09:24:12)), paise(2_496_000)),
            (at(time!(09:24:13)), paise(2_495_900)),
            (at(time!(09:24:14)), paise(2_495_850)),
            (fired, None),
        ]
    );
    assert_eq!(
        found.steps("range:high_trigger"),
        [(at(time!(09:45:00)), paise(2_499_235)), (fired, None)]
    );
    assert_eq!(
        found.steps("range:low_trigger"),
        [(at(time!(09:45:00)), paise(2_495_350)), (fired, None)]
    );
    assert_eq!(
        found.def("range:high").unwrap().chart,
        LevelChart::Anchor(Anchor::Spot)
    );
    assert_eq!(
        found.steps("leg:0:range_stop"),
        [
            (at(time!(11:42:17)), paise(2_495_850)),
            (at(time!(14:00:00)), None),
        ]
    );
    assert_eq!(found.marks(), [(fired, LevelMark::Breakout { high: true })]);
}

fn sides() -> crate::spec::document::Document {
    bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "14:30:00"] });
        doc["entry"] = json!({
            "type": "condition_sides", "max_entries": 2,
            "sides": [
                { "expr": "spot < 24960", "open": ["pe_short"] },
                { "expr": "spot > 25050", "open": ["ce_short"] }
            ]
        });
    })
}

#[test]
fn a_sides_day_marks_the_side_that_entered_and_each_edge_spent_with_why() {
    let found = recorded(&sides());
    assert_eq!(
        found.marks(),
        [
            (
                at(time!(09:24:13)),
                LevelMark::Entry {
                    side: 0,
                    legs: vec![1]
                }
            ),
            (
                at(time!(11:42:16)),
                LevelMark::Spent {
                    side: 1,
                    why: "leg_open"
                }
            ),
            (
                at(time!(13:59:59)),
                LevelMark::Spent {
                    side: 0,
                    why: "leg_open"
                }
            ),
        ]
    );
    let level = found.def("entry:0:0:right").unwrap();
    assert_eq!(level.role, LevelRole::Level);
    assert_eq!(level.chart, LevelChart::Anchor(Anchor::Spot));
    assert!(found.def("entry:0:0:left").is_none());
    assert_eq!(
        found.line("entry:1:0:right"),
        [(at(time!(09:15:00)), 2_505_000.0)]
    );
}

#[test]
fn a_condition_day_is_the_same_with_the_record_on_and_off() {
    for document in [
        exiting_on(CROSSING),
        sides(),
        breakout(json!("opposite_end")),
    ] {
        let (_, off) = day_run(&document, false);
        let (_, on) = day_run(&document, true);
        assert_eq!(on, off);
    }
}

#[test]
fn an_overall_momentum_draws_the_combined_premium_and_its_trigger_until_it_enters() {
    let document = bare(|doc| {
        doc["timing"]["entry"] = json!({ "between": ["09:20:00", "12:00:00"] });
        doc["entry"] = json!({
            "type": "overall_momentum", "on": "combined_premium",
            "move": "points_down", "value_paise": 100
        });
    });
    let found = recorded(&document);
    assert_eq!(
        found.steps("entry:momentum:trigger"),
        [
            (at(time!(09:20:00)), paise(19_780)),
            (at(time!(09:24:13)), None),
        ]
    );
    let combined = "entry:momentum:combined";
    assert_eq!(line(&found, combined, time!(09:20:01)), Some(19_840.0));
    assert_eq!(line(&found, combined, time!(09:24:12)), Some(19_734.0));
    assert_eq!(line(&found, combined, time!(09:24:13)), None);
}
