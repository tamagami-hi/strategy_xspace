use crate::backtest::input::{Accepted, Extras};
use crate::backtest::support::{Bench, edited, fields};
use crate::clock::unix_second;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason, Side};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::tables::RiskFreeRateRow;
use serde_json::{Value, json};
use std::path::Path;
use time::macros::{date, time};
use time::{Date, Time};

const DAY_1: Date = date!(2026 - 10 - 26);
const RATE: RiskFreeRateRow = RiskFreeRateRow {
    id: 7,
    effective_from: date!(2026 - 01 - 01),
    rate_ppb: 52_500_000,
};

fn ms(at: Time) -> i64 {
    unix_second(DAY_1, at) as i64 * 1000
}

fn fills_of(folder: &Path) -> Vec<(i64, u16, Side, i64, FillReason)> {
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    fills
        .iter()
        .map(|f| (f.ts, f.leg, f.side, f.fill_price, f.reason))
        .collect()
}

fn events_of(folder: &Path, kind: &str) -> Vec<(i64, Option<u16>, String)> {
    let events: Vec<Event> = read_table(&folder.join(EVENTS_FILE)).unwrap();
    events
        .iter()
        .filter(|event| event.kind == kind)
        .map(|event| (event.ts, event.leg, event.detail.clone()))
        .collect()
}

fn straddle_by(rule: Value) -> Document {
    edited(|json| {
        for leg in 0..2 {
            json["legs"][leg]["strike"] = rule.clone();
            json["legs"][leg]["risk"]["stop_loss"] = Value::Null;
            json["legs"][leg]["reentry"] = Value::Null;
        }
        json["overall_risk"] = Value::Null;
        json["parameters"] = json!({});
    })
}

#[test]
fn a_premium_rule_opens_the_strike_it_chose_and_fills_at_that_strike_s_touch() {
    let bench = Bench::examples();
    let document = straddle_by(json!({ "type": "premium_gte", "threshold_paise": 5_000 }));
    let (folder, _) = bench.run(&document, fields(DAY_1, DAY_1));
    use FillReason::{Entry, TimeExit};
    assert_eq!(
        fills_of(folder.path()),
        [
            (ms(time!(09:20:01)), 0, Side::Sell, 5_640, Entry),
            (ms(time!(09:20:01)), 1, Side::Sell, 5_185, Entry),
            (ms(time!(15:15:01)), 0, Side::Buy, 4_520, TimeExit),
            (ms(time!(15:15:01)), 1, Side::Buy, 5_000, TimeExit),
        ]
    );
}

#[test]
fn a_delta_rule_under_plain_run_is_unresolved_and_the_day_reports_the_missing_rate_once() {
    let bench = Bench::examples();
    let document = straddle_by(json!({ "type": "closest_delta", "target": 0.25 }));
    let (folder, _) = bench.run(&document, fields(DAY_1, DAY_1));
    assert!(fills_of(folder.path()).is_empty());
    let at = ms(time!(09:20:00));
    let reason = r#"{"reason":"no_risk_free_rate"}"#.to_string();
    assert_eq!(
        events_of(folder.path(), "unresolved_leg"),
        [(at, Some(0), reason.clone()), (at, Some(1), reason)]
    );
    assert_eq!(
        events_of(folder.path(), "no_risk_free_rate"),
        [(at, None, r#"{"date":"2026-10-26"}"#.to_string())]
    );
}

#[test]
fn a_delta_rule_with_a_rate_in_force_opens_its_strike_and_the_run_lists_the_rate_it_used() {
    let bench = Bench::examples();
    let document = straddle_by(json!({ "type": "closest_delta", "target": 0.25 }));
    let rates = [RATE];
    let extras = Extras {
        accepted: Accepted::default(),
        risk_free_rates: &rates,
        market_rows: &[],
    };
    let (folder, summary) = bench.run_with(&document, fields(DAY_1, DAY_1), &extras);
    use FillReason::{Entry, TimeExit};
    assert_eq!(
        fills_of(folder.path()),
        [
            (ms(time!(09:20:01)), 0, Side::Sell, 4_140, Entry),
            (ms(time!(09:20:01)), 1, Side::Sell, 3_685, Entry),
            (ms(time!(15:15:01)), 0, Side::Buy, 3_020, TimeExit),
            (ms(time!(15:15:01)), 1, Side::Buy, 3_500, TimeExit),
        ]
    );
    let rows = summary.unwrap().rows;
    assert_eq!(rows.risk_free_rates.into_iter().collect::<Vec<_>>(), [7]);
}

#[test]
fn a_rule_that_finds_nothing_leaves_the_leg_unresolved_and_skip_leg_enters_the_others() {
    let bench = Bench::examples();
    let document = edited(|json| {
        json["on_unresolved_leg"] = Value::from("skip_leg");
        json["legs"][0]["strike"] = json!({ "type": "premium_gte", "threshold_paise": 99_999 });
        for leg in 0..2 {
            json["legs"][leg]["risk"]["stop_loss"] = Value::Null;
            json["legs"][leg]["reentry"] = Value::Null;
        }
        json["overall_risk"] = Value::Null;
        json["parameters"] = json!({});
    });
    let (folder, _) = bench.run(&document, fields(DAY_1, DAY_1));
    use FillReason::{Entry, TimeExit};
    assert_eq!(
        fills_of(folder.path()),
        [
            (ms(time!(09:20:01)), 1, Side::Sell, 9_685, Entry),
            (ms(time!(15:15:01)), 1, Side::Buy, 9_500, TimeExit),
        ]
    );
    assert_eq!(
        events_of(folder.path(), "unresolved_leg"),
        [(
            ms(time!(09:20:00)),
            Some(0),
            r#"{"reason":"no_strike"}"#.to_string()
        )]
    );
}
