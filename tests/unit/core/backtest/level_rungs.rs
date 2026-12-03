use super::tests::{at, bare, recorded};
use super::{LevelChart, LevelRole};
use crate::expr::Anchor;
use crate::spec::levels::ONE;
use serde_json::json;
use time::macros::time;

const LADDER: &str = r#"straddle("atm") crosses_above 1.02 * first_known(ema(straddle("atm"), 5), ema(straddle("atm"), 3))"#;
const FLAT_RUNG: &str = r#"straddle("atm") crosses_above 1.02 * first_known(highest(ema(straddle("atm"), 1), 1h), ema(straddle("atm"), 3))"#;
const SPREAD: &str = "combined_premium crosses_above 1.02 * first_known(ema(combined_premium, 5), ema(combined_premium, 3))";

fn exiting_on(expr: &str) -> crate::spec::document::Document {
    bare(|doc| {
        doc["exit_conditions"] = json!([{ "expr": expr, "exit": "all" }]);
    })
}

fn rounded(value: f64) -> f64 {
    (value * 10_000.0).round() / 10_000.0
}

#[test]
fn each_rung_is_drawn_from_the_second_it_is_known_and_the_trailing_line_steps_onto_the_longer() {
    let found = recorded(&exiting_on(LADDER));
    let short: Vec<(u64, f64)> = found
        .line("exit:0:0:right:rung:1")
        .into_iter()
        .map(|(s, v)| (s, rounded(v)))
        .collect();
    assert_eq!(
        short[..3],
        [
            (at(time!(09:20:01)), 20_322.0),
            (at(time!(09:24:12)), 20_225.0),
            (at(time!(09:24:13)), 20_185.0),
        ]
    );
    let long = found.line("exit:0:0:right:rung:0");
    assert_eq!(long[0].0, at(time!(09:24:13)));
    assert_eq!(rounded(long[0].1), 20_248.0);
    assert_eq!(
        found.steps("exit:0:0:right:chosen")[..2],
        [
            (at(time!(09:20:01)), Some(ONE)),
            (at(time!(09:24:13)), Some(0))
        ]
    );
    let trailing = |clock| found.line_at("exit:0:0:right", clock).map(rounded);
    assert_eq!(trailing(time!(09:24:12)), Some(20_225.24));
    assert_eq!(trailing(time!(09:24:13)), Some(20_247.816));
    let rung = found.def("exit:0:0:right:rung:0").unwrap();
    assert_eq!(rung.role, LevelRole::Rung);
    assert_eq!(rung.label, "5 s");
    assert_eq!(rung.chart, LevelChart::Anchor(Anchor::AtmStraddle));
}

#[test]
fn a_rung_is_recorded_only_when_its_value_changes() {
    let found = recorded(&exiting_on(FLAT_RUNG));
    let flat: Vec<(u64, f64)> = found
        .line("exit:0:0:right:rung:0")
        .into_iter()
        .map(|(s, v)| (s, rounded(v)))
        .collect();
    assert_eq!(
        flat[..3],
        [
            (at(time!(09:20:00)), 20_451.0),
            (at(time!(11:42:17)), 20_679.0),
            (at(time!(12:30:00)), 20_686.0),
        ]
    );
    assert!(flat.len() < found.levels.seconds.len() / 2);
    assert_eq!(
        found.steps("exit:0:0:right:chosen"),
        [
            (at(time!(09:20:00)), Some(0)),
            (at(time!(11:42:16)), Some(ONE)),
            (at(time!(11:42:17)), Some(0)),
        ]
    );
}

#[test]
fn a_ladder_over_the_spread_goes_on_the_condition_s_own_chart() {
    let found = recorded(&exiting_on(SPREAD));
    let rung = found.def("exit:0:0:right:rung:1").unwrap();
    assert_eq!(rung.chart, LevelChart::Condition("exit:0:0".into()));
    let short = found.line("exit:0:0:right:rung:1")[0].0;
    let long = found.line("exit:0:0:right:rung:0")[0].0;
    assert!(short < long, "{short} {long}");
    assert_eq!(
        found.def("exit:0:0:left").unwrap().chart,
        LevelChart::Condition("exit:0:0".into())
    );
}
