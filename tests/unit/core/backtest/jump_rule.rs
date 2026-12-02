use super::condition_sides::{book, leg, row, side};
use super::leg_risk::{Row, fills_of};
use crate::backtest::support::{Bench, fields};
use crate::results::fills::FillReason::{Entry, TimeExit};
use crate::results::fills::Side::{Buy, Sell};
use crate::spec::document::Document;
use serde_json::json;
use time::Date;
use time::macros::{date, time};

const CALL_DAY: Date = date!(2026 - 11 - 11);
const PUT_DAY: Date = date!(2026 - 11 - 12);

const C: &str = r#"bar(straddle("atm"), "1m").close"#;
const V: &str = r#"straddle_vwap("atm")"#;
const P: &str = r#"bar(spot, "1m").close"#;

fn moved() -> String {
    let window = r#"param("window")"#;
    let jump = format!(r#"{C} > {V} and {C} >= param("jump") * lowest({C}, {window})"#);
    let rise = format!("{P} - at_lowest({C}, {P}, {window})");
    format!("last_when({jump}, {rise}, {window})")
}

fn jump_rule() -> Document {
    let legs = vec![
        leg("ce_short", "CE", "sell", "ATM"),
        leg("ce_hedge", "CE", "buy", "OTM4"),
        leg("pe_short", "PE", "sell", "ATM"),
        leg("pe_hedge", "PE", "buy", "OTM4"),
    ];
    let moved = moved();
    let calls = side(
        &format!("{C} < {V} and {moved} > 0"),
        &["ce_short", "ce_hedge"],
    );
    let puts = side(
        &format!("{C} < {V} and {moved} < 0"),
        &["pe_short", "pe_hedge"],
    );
    book(legs, vec![calls, puts], |doc| {
        doc["parameters"] = json!({
            "jump": { "value": 1.05, "sweep": null },
            "window": { "value": "30m", "sweep": null }
        });
        doc["entry"]["max_entries"] = json!(1);
    })
}

fn run(from: Date, to: Date) -> Vec<Row> {
    let bench = Bench::jump();
    let (folder, result) = bench.run(&jump_rule(), fields(from, to));
    result.unwrap();
    fills_of(folder.path())
}

#[test]
fn the_straddle_jump_rule_sells_the_call_side_after_a_rise_and_the_put_side_after_a_fall() {
    let entered = (time!(09:46:01), time!(09:46:00));
    let left = (time!(15:15:01), time!(15:15:00));
    assert_eq!(
        run(CALL_DAY, PUT_DAY),
        [
            row(CALL_DAY, entered, 0, Sell, 8_120, Entry),
            row(CALL_DAY, entered, 1, Buy, 2_140, Entry),
            row(CALL_DAY, left, 0, Buy, 7_515, TimeExit),
            row(CALL_DAY, left, 1, Sell, 1_495, TimeExit),
            row(PUT_DAY, entered, 2, Sell, 8_120, Entry),
            row(PUT_DAY, entered, 3, Buy, 2_140, Entry),
            row(PUT_DAY, left, 2, Buy, 7_515, TimeExit),
            row(PUT_DAY, left, 3, Sell, 1_495, TimeExit),
        ]
    );
}
