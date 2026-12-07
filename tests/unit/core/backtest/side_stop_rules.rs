use super::{HAND_OVER, alone_under, own_stop, pair_under, premium, together};
use crate::backtest::books::{PUT_EXPR, shorts};
use crate::backtest::condition_sides::{PUT_DAY, run, side};
use crate::backtest::leg_risk::Row;
use crate::results::fills::FillReason::{self, OverallSl, TimeExit};
use crate::spec::document::Document;
use serde_json::{Value, json};

fn mtm(paise: i64) -> Value {
    json!({ "type": "mtm", "value_paise": paise })
}

fn risk(stop: Value) -> Value {
    json!({
        "stop_loss": stop, "target": null, "trailing": null,
        "lock_and_trail": null, "check_on": { "type": "ltp" }
    })
}

fn moving(stop: Value, key: &str, rule: Value) -> Value {
    let mut risk = risk(stop);
    risk[key] = rule;
    risk
}

fn put_alone(risk: Value) -> Vec<Row> {
    alone_under("pe_short", "PE", PUT_EXPR, risk)
}

fn call_alone(risk: Value) -> Vec<Row> {
    alone_under("ce_short", "CE", HAND_OVER, risk)
}

fn ends(rows: &[Row]) -> Option<FillReason> {
    rows.last().map(|row| row.5)
}

fn parameterised(put_pct: i64, call_paise: i64) -> Document {
    let put_stop = json!({ "type": "premium_pct", "value": { "param": "put_stop" } });
    let call_stop = json!({ "type": "mtm", "value_paise": { "param": "call_stop" } });
    let put = own_stop(side(PUT_EXPR, &["pe_short"]), Some(put_stop));
    let call = own_stop(side(HAND_OVER, &["ce_short"]), Some(call_stop));
    shorts(put, call, |doc| {
        doc["overall_risk"] = risk(premium(50));
        doc["parameters"] = json!({
            "put_stop": { "value": put_pct },
            "call_stop": { "value": call_paise }
        });
    })
}

#[test]
fn an_mtm_side_stop_under_a_premium_pct_overall_stop_equals_its_side_run_apart() {
    let put_ten = put_alone(risk(premium(10)));
    let put_holds = put_alone(risk(mtm(-100_000)));
    let put_stops = put_alone(risk(mtm(-90_000)));
    let call_holds = call_alone(risk(mtm(-100_000)));
    let call_stops = call_alone(risk(mtm(-50_000)));
    assert_eq!(ends(&put_alone(risk(premium(15)))), Some(TimeExit));
    assert_eq!(ends(&call_alone(risk(premium(10)))), Some(OverallSl));
    assert_eq!(ends(&put_holds), Some(TimeExit), "{put_holds:?}");
    assert_eq!(ends(&put_stops), Some(OverallSl), "{put_stops:?}");
    assert_eq!(ends(&call_holds), Some(TimeExit), "{call_holds:?}");
    assert_eq!(ends(&call_stops), Some(OverallSl), "{call_stops:?}");
    let cases = [
        (
            15,
            Some(-90_000),
            Some(-50_000),
            together(put_stops, call_stops),
        ),
        (10, Some(-100_000), None, put_holds),
        (10, None, Some(-100_000), together(put_ten, call_holds)),
    ];
    for (overall, put, call, wanted) in cases {
        let document = pair_under(
            risk(premium(overall)),
            put.map(mtm),
            call.map(mtm),
            HAND_OVER,
        );
        let found = run(&document, PUT_DAY, PUT_DAY);
        assert_eq!(
            found, wanted,
            "overall {overall}%, put {put:?}, call {call:?}"
        );
    }
}

#[test]
fn a_side_stop_named_by_a_parameter_is_resolved_and_equals_its_side_run_apart() {
    let put_ten = put_alone(risk(premium(10)));
    let put_fifteen = put_alone(risk(premium(15)));
    let call_holds = call_alone(risk(mtm(-100_000)));
    let call_stops = call_alone(risk(mtm(-50_000)));
    assert_eq!(ends(&put_ten), Some(OverallSl), "{put_ten:?}");
    assert_eq!(ends(&put_fifteen), Some(TimeExit), "{put_fifteen:?}");
    assert_eq!(ends(&call_holds), Some(TimeExit), "{call_holds:?}");
    assert_eq!(ends(&call_stops), Some(OverallSl), "{call_stops:?}");
    let cases = [
        (10, -100_000, together(put_ten.clone(), call_holds)),
        (10, -50_000, together(put_ten, call_stops)),
        (15, -50_000, put_fifteen),
    ];
    for (put, call, wanted) in cases {
        let found = run(&parameterised(put, call), PUT_DAY, PUT_DAY);
        assert_eq!(found, wanted, "put_stop {put}, call_stop {call}");
    }
}

#[test]
fn the_overall_trail_and_lock_move_from_a_side_s_own_stop_on_its_book_alone() {
    let trailing = json!({ "x_paise": 50_000, "y_paise": 10_000 });
    let lock = json!({
        "lock_at_paise": 50_000, "lock_profit_paise": 0,
        "trail_every_paise": 100_000, "trail_by_paise": 10_000
    });
    let rules = [("trailing", trailing), ("lock_and_trail", lock)];
    assert_eq!(ends(&put_alone(risk(mtm(-100_000)))), Some(TimeExit));
    for (key, rule) in rules {
        let put = put_alone(moving(mtm(-100_000), key, rule.clone()));
        let call = call_alone(moving(mtm(-95_000), key, rule.clone()));
        assert_eq!(ends(&put), Some(OverallSl), "{key}: {put:?}");
        assert_eq!(ends(&call), Some(TimeExit), "{key}: {call:?}");
        let document = pair_under(
            moving(premium(50), key, rule),
            Some(mtm(-100_000)),
            Some(mtm(-95_000)),
            HAND_OVER,
        );
        let found = run(&document, PUT_DAY, PUT_DAY);
        assert_eq!(found, together(put, call), "{key}");
    }
}
