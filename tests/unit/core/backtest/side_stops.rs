#[path = "side_stop_rules.rs"]
mod side_stop_rules;

use super::book_replay::{Replayed, at};
use super::books::{CALL_EXPR, PUT_EXPR, per_side, premium_stop, shorts, with};
use super::condition_sides::{PUT_DAY, leg, run, side};
use super::leg_risk::Row;
use crate::results::fills::FillReason::{OverallSl, TimeExit};
use crate::spec::document::Document;
use crate::spec::levels::ONE;
use serde_json::{Value, json};
use time::macros::time;

const HAND_OVER: &str = "time >= 10:05:00";

fn premium(pct: i64) -> Value {
    json!({ "type": "premium_pct", "value": pct })
}

fn own_stop(side: Value, stop: Option<Value>) -> Value {
    match stop {
        Some(stop) => with(side, "stop_loss", stop),
        None => side,
    }
}

fn pair_under(risk: Value, put: Option<Value>, call: Option<Value>, call_expr: &str) -> Document {
    let put_side = own_stop(side(PUT_EXPR, &["pe_short"]), put);
    let call_side = own_stop(side(call_expr, &["ce_short"]), call);
    shorts(put_side, call_side, |doc| doc["overall_risk"] = risk)
}

fn pair(overall: Option<i64>, put: Option<i64>, call: Option<i64>, call_expr: &str) -> Document {
    let mut risk = premium_stop(overall.unwrap_or(10));
    if overall.is_none() {
        risk["stop_loss"] = Value::Null;
    }
    pair_under(risk, put.map(premium), call.map(premium), call_expr)
}

fn alone_under(id: &str, option: &str, expr: &str, risk: Value) -> Vec<Row> {
    let legs = vec![leg(id, option, "sell", "ATM")];
    let document = per_side(legs, vec![side(expr, &[id])], |doc| {
        doc["entry"].as_object_mut().unwrap().remove("books");
        doc["overall_risk"] = risk;
    });
    run(&document, PUT_DAY, PUT_DAY)
}

fn alone(id: &str, option: &str, expr: &str, pct: i64) -> Vec<Row> {
    alone_under(id, option, expr, premium_stop(pct))
}

fn together(put: Vec<Row>, call: Vec<Row>) -> Vec<Row> {
    let moved = call
        .into_iter()
        .map(|(ts, decided, _, side, price, reason)| (ts, decided, 1, side, price, reason));
    let mut rows: Vec<Row> = put.into_iter().chain(moved).collect();
    rows.sort_by_key(|row| (row.0, row.2));
    rows
}

#[test]
fn a_pair_whose_sides_stop_at_their_own_levels_equals_the_two_strategies_run_apart() {
    let put = alone("pe_short", "PE", PUT_EXPR, 10);
    let (call_10, call_15) = (
        alone("ce_short", "CE", HAND_OVER, 10),
        alone("ce_short", "CE", HAND_OVER, 15),
    );
    assert_eq!(put.last().map(|row| row.5), Some(OverallSl), "{put:?}");
    assert_eq!(
        call_10.last().map(|row| row.5),
        Some(OverallSl),
        "{call_10:?}"
    );
    assert_eq!(
        call_15.last().map(|row| row.5),
        Some(TimeExit),
        "{call_15:?}"
    );
    let stops_apart = together(put.clone(), call_15);
    let both_ten = together(put, call_10);
    let cases = [
        (Some(10), None, Some(15), &stops_apart),
        (Some(50), Some(10), Some(15), &stops_apart),
        (None, Some(10), Some(15), &stops_apart),
        (Some(15), Some(10), None, &stops_apart),
        (Some(15), Some(10), Some(10), &both_ten),
        (Some(10), None, None, &both_ten),
    ];
    for (overall, put, call, wanted) in cases {
        let found = run(&pair(overall, put, call, HAND_OVER), PUT_DAY, PUT_DAY);
        assert_eq!(
            &found, wanted,
            "overall {overall:?}, put {put:?}, call {call:?}"
        );
    }
}

#[test]
fn the_replay_draws_each_side_s_own_stop_on_its_book() {
    let (put, call) = (10_780 * 65, 9_495 * 65);
    let realised = i128::from(-(12_300 - 10_780) * 65) * ONE;
    let part = |premium: i64, pct: i128| i128::from(premium) * ONE * pct / 100;
    let (stopped, ended) = (at(time!(10:05)), at(time!(15:15:01)));
    let wanted = [
        (at(time!(09:50:01)), Some(-part(put, 10))),
        (stopped, None),
        (at(time!(10:20:01)), Some(realised - part(call, 15))),
        (ended, None),
    ];
    for overall in [Some(50), None] {
        let document = pair(overall, Some(10), Some(15), CALL_EXPR);
        let replayed = Replayed::of(&document);
        let defs = replayed.levels.defs.as_ref().unwrap();
        assert!(
            defs.iter().any(|def| def.key == "book:stop"),
            "overall {overall:?}"
        );
        assert_eq!(replayed.steps("book:stop"), wanted, "overall {overall:?}");
        assert_eq!(replayed.fills(), run(&document, PUT_DAY, PUT_DAY));
    }
}
