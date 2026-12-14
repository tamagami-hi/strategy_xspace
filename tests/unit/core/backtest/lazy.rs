use super::leg_risk::{DAY_1, Row, bare, ms, pct, put_time_exit, run};
use crate::backtest::support::{Bench, fields};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FillReason, Side};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::support::example_a;
use serde_json::{Value, json};
use time::Time;
use time::macros::time;

fn hedge(side: &str) -> Value {
    let mut leg = example_a()["legs"][1].clone();
    leg["id"] = json!("hedge");
    leg["instrument"]["side"] = json!(side);
    leg["risk"]["stop_loss"] = Value::Null;
    leg["reentry"] = Value::Null;
    leg
}

fn opened_on_the_stop(edit: impl FnOnce(&mut Value)) -> Document {
    bare(|doc| {
        doc["legs"][0]["risk"]["stop_loss"] = pct(25);
        doc["legs"][0]["on_stop_loss"] = json!({ "open_lazy": ["hedge"] });
        doc["lazy_legs"] = json!([hedge("PE")]);
        edit(doc);
    })
}

fn call_stopped() -> Row {
    (
        ms(time!(11:42:18)),
        ms(time!(11:42:17)),
        0,
        Side::Buy,
        12_710,
        FillReason::StopLoss,
    )
}

fn hedge_time_exit() -> Row {
    (
        ms(time!(15:15:01)),
        ms(time!(15:15)),
        2,
        Side::Buy,
        11_000,
        FillReason::TimeExit,
    )
}

fn hedge_opened(filled: Time, decided: Time, price: i64) -> Row {
    (
        ms(filled),
        ms(decided),
        2,
        Side::Sell,
        price,
        FillReason::Entry,
    )
}

#[test]
fn a_stop_opens_its_lazy_leg_at_the_next_second_resolved_there() {
    assert_eq!(
        run(&opened_on_the_stop(|_| {}))[2..],
        [
            call_stopped(),
            hedge_opened(time!(12:30), time!(11:42:18), 9_990),
            put_time_exit(),
            hedge_time_exit(),
        ]
    );
}

#[test]
fn a_target_opens_its_lazy_leg_and_a_stop_of_the_same_leg_would_not() {
    let document = bare(|doc| {
        doc["legs"][1]["risk"]["target"] = json!({ "type": "premium", "level_paise": 8_000 });
        doc["legs"][1]["on_target"] = json!({ "open_lazy": ["hedge"] });
        doc["lazy_legs"] = json!([hedge("CE")]);
    });
    assert_eq!(
        run(&document)[2..],
        [
            (
                ms(time!(11:42:17)),
                ms(time!(11:42:16)),
                1,
                Side::Buy,
                7_600,
                FillReason::Target
            ),
            hedge_opened(time!(11:42:18), time!(11:42:17), 11_190),
            (
                ms(time!(15:15:01)),
                ms(time!(15:15)),
                0,
                Side::Buy,
                9_020,
                FillReason::TimeExit
            ),
            (
                ms(time!(15:15:01)),
                ms(time!(15:15)),
                2,
                Side::Buy,
                7_520,
                FillReason::TimeExit
            ),
        ]
    );
}

#[test]
fn a_lazy_leg_has_its_own_stop_once_it_is_open() {
    let document = opened_on_the_stop(|doc| {
        doc["lazy_legs"][0]["risk"]["stop_loss"] = json!({ "type": "points", "value_paise": 500 });
    });
    assert_eq!(
        run(&document)[3..],
        [
            hedge_opened(time!(12:30), time!(11:42:18), 9_990),
            (
                ms(time!(13:05:44)),
                ms(time!(13:05:43)),
                2,
                Side::Buy,
                10_920,
                FillReason::StopLoss
            ),
            put_time_exit(),
        ]
    );
}

#[test]
fn a_lazy_leg_with_a_momentum_notes_its_price_when_opened_and_waits_for_the_move() {
    let document = opened_on_the_stop(|doc| {
        doc["lazy_legs"][0]["momentum"] = json!({ "type": "points_up", "value": 500 });
    });
    assert_eq!(
        run(&document)[3..],
        [
            hedge_opened(time!(13:05:43), time!(12:30), 10_890),
            put_time_exit(),
            hedge_time_exit(),
        ]
    );
}

#[test]
fn no_lazy_leg_opens_after_no_reentry_after() {
    let document = opened_on_the_stop(|doc| {
        doc["timing"]["no_reentry_after"] = json!("11:00:00");
    });
    assert_eq!(run(&document)[2..], [call_stopped(), put_time_exit()]);
}

#[test]
fn an_overall_exit_in_the_same_second_keeps_the_lazy_leg_shut() {
    let document = opened_on_the_stop(|doc| {
        doc["legs"][0]["risk"]["stop_loss"] = json!({ "type": "premium", "level_paise": 12_674 });
        doc["overall_risk"] = json!({
            "stop_loss": { "type": "mtm", "value_paise": -29_000 },
            "check_on": { "type": "ltp" }
        });
    });
    let (filled, decided) = (ms(time!(11:42:17)), ms(time!(11:42:16)));
    assert_eq!(
        run(&document)[2..],
        [
            (filled, decided, 0, Side::Buy, 12_690, FillReason::StopLoss),
            (filled, decided, 1, Side::Buy, 7_600, FillReason::OverallSl),
        ]
    );
}

#[test]
fn the_overall_mtm_counts_an_open_lazy_leg() {
    let document = opened_on_the_stop(|doc| {
        doc["overall_risk"] = json!({
            "stop_loss": null,
            "daily_limits": { "max_loss_paise": 400_000, "max_profit_paise": null },
            "check_on": { "type": "ltp" }
        });
    });
    let (filled, decided) = (ms(time!(14:00)), ms(time!(13:59:59)));
    assert_eq!(
        run(&document)[4..],
        [
            (filled, decided, 1, Side::Buy, 12_115, FillReason::OverallSl),
            (filled, decided, 2, Side::Buy, 13_615, FillReason::OverallSl),
        ]
    );
}

fn logged(document: &Document, kind: &str) -> Vec<(i64, Option<u16>, Value)> {
    let (folder, _) = Bench::examples().run(document, fields(DAY_1, DAY_1));
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    events
        .into_iter()
        .filter(|event| event.kind == kind)
        .map(|event| {
            let detail = serde_json::from_str(&event.detail).unwrap();
            (event.ts, event.leg, detail)
        })
        .collect()
}

fn adjustments(document: &Document) -> Vec<(i64, Option<u16>, Value)> {
    logged(document, "adjustment")
}

#[test]
fn a_lazy_leg_armed_names_the_rule_that_armed_it() {
    assert_eq!(
        logged(&opened_on_the_stop(|_| {}), "lazy_armed"),
        [(
            ms(time!(11:42:17)),
            Some(2),
            json!({ "by": "ce_short", "on": "stop_loss" })
        )]
    );
}

#[test]
fn a_lazy_leg_opened_by_a_stop_is_named_an_adjustment_at_its_decision() {
    assert_eq!(
        adjustments(&opened_on_the_stop(|_| {})),
        [(
            ms(time!(11:42:18)),
            Some(2),
            json!({ "by": "ce_short", "on": "stop_loss" })
        )]
    );
}

#[test]
fn a_lazy_leg_opened_by_a_target_names_the_target() {
    let document = bare(|doc| {
        doc["legs"][1]["risk"]["target"] = json!({ "type": "premium", "level_paise": 8_000 });
        doc["legs"][1]["on_target"] = json!({ "open_lazy": ["hedge"] });
        doc["lazy_legs"] = json!([hedge("CE")]);
    });
    assert_eq!(
        adjustments(&document),
        [(
            ms(time!(11:42:17)),
            Some(2),
            json!({ "by": "pe_short", "on": "target" })
        )]
    );
}

#[test]
fn a_lazy_leg_that_never_opens_is_no_adjustment() {
    let document = opened_on_the_stop(|doc| {
        doc["timing"]["no_reentry_after"] = json!("11:00:00");
    });
    assert_eq!(adjustments(&document), []);
}
