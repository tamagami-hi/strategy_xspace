use crate::backtest::input::FillModel;
use crate::backtest::support::{Bench, edited, fields};
use crate::clock::unix_second;
use crate::results::fills::{Fill, FillReason, Side};
use crate::sim::book::Sim;
use crate::sim::fill::Model;
use crate::sim::order::Context;
use crate::sim::support::{OPEN, Script, ce, context, order};
use crate::spec::document::Document;
use time::macros::{date, time};
use time::{Date, Time};

fn ending(end: &str, exit: &str, put_only: bool) -> Document {
    edited(|json| {
        json["session"]["end"] = end.into();
        json["timing"]["exit_time"] = exit.into();
        if put_only {
            json["legs"] = serde_json::json!([json["legs"][1].clone()]);
        }
        json["legs"][0]["reentry"] = serde_json::Value::Null;
        json["overall_risk"]["stop_loss"] = serde_json::Value::Null;
    })
}

fn exits(date: Date, document: &Document) -> Vec<Fill> {
    let simulated = Bench::examples().simulate(document, fields(date, date), None);
    simulated
        .fills
        .into_iter()
        .filter(|fill| !fill.opens)
        .collect()
}

fn ms(date: Date, at: Time) -> i64 {
    (unix_second(date, at) * 1000) as i64
}

#[test]
fn an_exit_decided_in_the_last_stepped_second_fills_at_the_next_captured_touch() {
    let date = date!(2026 - 10 - 21);
    let filled = exits(date, &ending("15:15:01", "15:15:00", false));
    assert_eq!(filled.len(), 2);
    for fill in &filled {
        assert_eq!(fill.reason, FillReason::TimeExit);
        assert_eq!(fill.decision_ts, ms(date, time!(15:15:00)));
        assert_eq!(fill.ts, ms(date, time!(15:15:01)));
        assert!(!fill.filled_at_decision_touch);
    }
    let prices: Vec<_> = filled.iter().map(|fill| fill.fill_price).collect();
    assert_eq!(prices, [8_030, 9_030]);
}

#[test]
fn an_expiry_day_exit_after_the_document_s_end_fills_at_the_market_not_the_settlement() {
    let date = date!(2026 - 10 - 20);
    let filled = exits(date, &ending("15:15:01", "15:15:00", true));
    assert_eq!(filled.len(), 1);
    assert_eq!(filled[0].reason, FillReason::TimeExit);
    assert_eq!(filled[0].ts, ms(date, time!(15:15:01)));
    assert_eq!(filled[0].fill_price, 9_030);
    assert!(!filled[0].settlement_approximate);
}

#[test]
fn an_expiry_day_exit_still_pending_at_the_close_fills_at_the_market_before_settlement() {
    let date = date!(2026 - 10 - 20);
    let filled = exits(date, &ending("15:30:00", "15:29:59", true));
    assert_eq!(filled.len(), 1);
    assert_eq!(filled[0].reason, FillReason::TimeExit);
    assert_eq!(filled[0].decision_ts, ms(date, time!(15:29:59)));
    assert!(filled[0].filled_at_decision_touch);
    assert_eq!(filled[0].fill_price, 8_970);
    assert!(!filled[0].settlement_approximate);
}

#[test]
fn after_the_document_s_end_an_entry_still_pending_is_left_to_the_close() {
    let mut script = Script::default();
    let mut sim = Sim::new(context(), "NIFTY", 1, 1);
    script.quote(ce(), OPEN, 10_170, 10_150, 10_190);
    script.quote(ce(), OPEN + 1, 10_160, 10_140, 10_180);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(ce(), 0, Side::Sell, FillReason::Entry))
        .unwrap();
    script.at_now(OPEN + 1);
    sim.fill_exits(&script, OPEN + 1);
    assert!(sim.has_pending(0));
    assert!(!sim.has_pending_exit());
    let day = sim.close_day();
    assert!(day.fills.is_empty());
    assert!(
        day.events
            .iter()
            .any(|event| event.kind == "entry_unfilled")
    );
}

#[test]
fn an_entry_priced_at_the_last_stepped_second_is_not_charged_without_a_trade() {
    let date = date!(2026 - 10 - 21);
    let document = edited(|json| {
        json["session"]["end"] = "15:20:00".into();
        json["timing"]["entry"]["at"] = "15:15:01".into();
        json["timing"]["exit_time"] = "15:19:00".into();
        json["timing"]["no_reentry_after"] = serde_json::Value::Null;
    });
    let mut run = fields(date, date);
    run.fill_model = FillModel::SameTouch;
    let simulated = Bench::examples().simulate(&document, run, None);
    assert!(simulated.fills.is_empty());
    assert!(simulated.trades.is_empty());
    assert_eq!(simulated.days[0].charges, Some(0));
    let unfilled = simulated
        .events
        .iter()
        .filter(|event| event.kind == "entry_unfilled")
        .count();
    assert_eq!(unfilled, 2);
}

#[test]
fn under_ltp_an_entry_priced_but_not_applied_at_the_close_is_dropped_with_no_charge() {
    let mut script = Script::default();
    let context = Context {
        model: Model::Ltp,
        ..context()
    };
    let mut sim = Sim::new(context, "NIFTY", 1, 1);
    script.quote(ce(), OPEN, 10_170, 10_150, 10_190);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(ce(), 0, Side::Sell, FillReason::Entry))
        .unwrap();
    let day = sim.close_day();
    assert!(day.fills.is_empty());
    assert!(day.trades.is_empty());
    assert_eq!(day.totals.charges, Some(0));
    assert!(
        day.events
            .iter()
            .any(|event| event.kind == "entry_unfilled")
    );
}
