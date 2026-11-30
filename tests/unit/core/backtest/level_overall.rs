use super::{at, overall, paise, recorded};
use crate::results::fills::FillReason;
use crate::spec::levels::ONE;
use serde_json::json;
use time::macros::time;

#[test]
fn the_overall_stop_trails_on_the_mtm_and_the_target_sits_above_the_base() {
    let found = recorded(&overall(json!({
        "stop_loss": { "type": "mtm", "value_paise": -150_000 },
        "target": { "type": "premium_pct", "value": 10 },
        "trailing": { "x_paise": 5_000, "y_paise": 2_000 }
    })));
    let exit = at(time!(13:59:59));
    assert_eq!(
        found.steps("book:stop"),
        [
            (at(time!(09:20:01)), paise(-150_000)),
            (at(time!(09:24:12)), paise(-148_000)),
            (at(time!(12:30:00)), paise(-142_000)),
            (exit, None),
        ]
    );
    assert_eq!(
        found.steps("book:base"),
        [(at(time!(09:20:01)), paise(0)), (exit, None)]
    );
    let target = Some(128_862 * ONE + ONE / 2);
    assert_eq!(
        found.steps("book:target"),
        [(at(time!(09:20:01)), target), (exit, None)]
    );
    assert_eq!(found.mtm_at(time!(09:20:01)), Some(-975.0));
    assert_eq!(found.mtm_at(time!(09:24:12)), Some(5_915.0));
    assert_eq!(found.mtm_at(time!(12:30:00)), Some(21_125.0));
    assert_eq!(found.mtm_at(time!(13:59:59)), Some(-193_765.0));
    let fills = found.exits();
    assert_eq!(fills[0].0, at(time!(14:00:00)));
    assert_eq!(fills[0].3, FillReason::OverallSl);
}

#[test]
fn the_daily_limits_are_two_lines_on_the_days_mtm() {
    let found = recorded(&overall(json!({
        "daily_limits": { "max_loss_paise": 180_000, "max_profit_paise": 500_000 }
    })));
    let exit = at(time!(13:59:59));
    assert_eq!(
        found.steps("book:max_loss"),
        [(at(time!(09:20:01)), paise(-180_000)), (exit, None)]
    );
    assert_eq!(
        found.steps("book:max_profit"),
        [(at(time!(09:20:01)), paise(500_000)), (exit, None)]
    );
    assert_eq!(found.exits()[0].0, at(time!(14:00:00)));
}

#[test]
fn a_protect_profit_stop_sits_on_the_mtm_where_the_premium_reaches_it() {
    let found = recorded(&overall(json!({
        "hybrid_stop_loss": {
            "mode": "protect_profit", "activation_decay_percent": 5,
            "base_sl": 1_350_000, "hard_sl": 2_000_000, "scaling_factor": 1,
            "trail_down_with_profit": false
        }
    })));
    let exit = at(time!(13:59:59));
    assert_eq!(
        found.steps("book:hybrid:base"),
        [(at(time!(09:20:01)), paise(-61_375)), (exit, None)]
    );
    assert!(found.steps("book:hybrid:hard").is_empty());
    assert!(found.mtm_at(time!(13:05:45)).unwrap() > -61_375.0);
    assert!(found.mtm_at(time!(13:59:59)).unwrap() <= -61_375.0);
    assert_eq!(found.exits()[0].0, at(time!(14:00:00)));
}

#[test]
fn a_cut_loss_scaled_stop_is_one_level_while_the_rise_is_past_its_activation() {
    let found = recorded(&overall(json!({
        "hybrid_stop_loss": {
            "mode": "cut_loss", "activation_decay_percent": 5,
            "base_sl": 3_000_000, "hard_sl": 4_000_000, "scaling_factor": 1,
            "trail_down_with_profit": false
        }
    })));
    let scaled = 1_288_625 * ONE - 2_999_872_203_631_496;
    assert_eq!(
        found.steps("book:hybrid:base"),
        [
            (at(time!(13:59:59)), Some(scaled)),
            (at(time!(14:30:00)), None),
        ]
    );
    assert_eq!(
        found.steps("book:hybrid:hard"),
        [
            (at(time!(09:20:01)), paise(1_288_625 - 4_000_000)),
            (at(time!(15:15:01)), None),
        ]
    );
}
