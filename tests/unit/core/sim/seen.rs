use crate::results::fills::{FillReason, Side};
use crate::sim::book::Sim;
use crate::sim::fill::Model;
use crate::sim::support::{OPEN, Script, ce, context, order, pe};

const PREVIOUS_CLOSE: i64 = 138_745;
const FIRST_TRADE: i64 = 38_885;

fn sim(model: Model) -> Sim<'static> {
    let mut context = context();
    context.model = model;
    Sim::new(context, "SENSEX", 1, 1)
}

fn step(script: &Script, sim: &mut Sim<'static>, seconds: std::ops::RangeInclusive<u64>) {
    for now in seconds {
        script.at_now(now);
        sim.fill_pending(script, now);
    }
}

fn no_oi_until_three(script: &mut Script) {
    for (second, oi) in [(OPEN, 0), (OPEN + 1, 0), (OPEN + 2, 0), (OPEN + 3, 400)] {
        let bid = 10_150 - (second - OPEN) as i64;
        script.quote(ce(), second, 10_170, bid, 10_190);
        script.trading(ce(), second, oi, 900);
    }
}

#[test]
fn an_entry_on_an_option_with_no_oi_fills_at_the_first_later_second_with_oi_and_a_touch() {
    let mut script = Script::default();
    let mut sim = sim(Model::NEXT_TOUCH);
    no_oi_until_three(&mut script);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(ce(), 0, Side::Sell, FillReason::Entry))
        .unwrap();
    step(&script, &mut sim, OPEN + 1..=OPEN + 2);
    assert!(sim.has_pending(0));
    step(&script, &mut sim, OPEN + 3..=OPEN + 3);
    let day = sim.close_day();
    let fill = &day.fills[0];
    assert_eq!(fill.ts, ((OPEN + 3) * 1000) as i64);
    assert_eq!(fill.decision_ts, (OPEN * 1000) as i64);
    assert_eq!(fill.fill_price, 10_147);
    assert_eq!(fill.fill_delay_seconds, 2);
    assert_eq!(fill.decision.ltp, Some(10_170));
    assert_eq!(fill.spread_slippage, Some((10_170 - 10_147) * 65));
}

#[test]
fn under_same_touch_an_entry_with_no_oi_waits_too() {
    let mut script = Script::default();
    let mut sim = sim(Model::SAME_TOUCH);
    no_oi_until_three(&mut script);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(ce(), 0, Side::Sell, FillReason::Entry))
        .unwrap();
    step(&script, &mut sim, OPEN + 1..=OPEN + 4);
    let day = sim.close_day();
    assert_eq!(day.fills[0].ts, ((OPEN + 3) * 1000) as i64);
    assert_eq!(day.fills[0].fill_price, 10_147);
    assert_eq!(day.fills[0].fill_delay_seconds, 3);
}

#[test]
fn an_exit_does_not_wait_for_oi() {
    let mut script = Script::default();
    let mut sim = sim(Model::NEXT_TOUCH);
    script.quote(ce(), OPEN, 10_170, 10_150, 10_190);
    script.quote(ce(), OPEN + 1, 10_160, 10_140, 10_180);
    script.quote(ce(), OPEN + 2, 10_160, 10_140, 10_180);
    script.quote(ce(), OPEN + 3, 10_100, 10_080, 10_120);
    script.trading(ce(), OPEN + 2, 0, 900);
    script.trading(ce(), OPEN + 3, 0, 900);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(ce(), 0, Side::Sell, FillReason::Entry))
        .unwrap();
    step(&script, &mut sim, OPEN + 1..=OPEN + 2);
    sim.exit(&script, OPEN + 2, 0, FillReason::StopLoss)
        .unwrap();
    step(&script, &mut sim, OPEN + 3..=OPEN + 3);
    let day = sim.close_day();
    assert_eq!(day.fills[1].ts, ((OPEN + 3) * 1000) as i64);
    assert_eq!(day.fills[1].fill_price, 10_120);
}

fn untraded_open(script: &mut Script, first_trade: Option<u64>) {
    for k in 0..=8 {
        script.quote(pe(), OPEN + k, PREVIOUS_CLOSE, 38_000, 38_400);
        script.trading(pe(), OPEN + k, 500, 0);
    }
    if let Some(at) = first_trade {
        for k in at..=8 {
            script.quote(pe(), OPEN + k, FIRST_TRADE + k as i64, 38_000, 38_400);
            script.trading(pe(), OPEN + k, 500, 75 * k);
        }
    }
}

#[test]
fn a_leg_not_traded_yet_is_measured_against_its_first_traded_ltp() {
    let mut script = Script::default();
    let mut sim = sim(Model::NEXT_TOUCH);
    untraded_open(&mut script, Some(6));
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(pe(), 1, Side::Sell, FillReason::Entry))
        .unwrap();
    step(&script, &mut sim, OPEN + 1..=OPEN + 1);
    assert_eq!(sim.fills()[0].fill_price, 38_000);
    assert_eq!(sim.fills()[0].spread_slippage, None);
    step(&script, &mut sim, OPEN + 2..=OPEN + 8);
    let day = sim.close_day();
    let fill = &day.fills[0];
    assert_eq!(fill.decision.ltp, Some(FIRST_TRADE + 6));
    assert_eq!(fill.spread_slippage, Some((FIRST_TRADE + 6 - 38_000) * 65));
    assert_eq!(day.totals.spread_slippage, Some(891 * 65));
    assert!(
        !day.events
            .iter()
            .any(|event| event.kind == "seen_price_unknown")
    );
}

#[test]
fn a_leg_traded_before_the_decision_keeps_the_decision_second_s_ltp() {
    let mut script = Script::default();
    let mut sim = sim(Model::NEXT_TOUCH);
    untraded_open(&mut script, Some(2));
    script.at_now(OPEN + 3);
    sim.decide(
        &script,
        OPEN + 3,
        order(pe(), 1, Side::Sell, FillReason::Entry),
    )
    .unwrap();
    step(&script, &mut sim, OPEN + 4..=OPEN + 8);
    let day = sim.close_day();
    assert_eq!(day.fills[0].decision.ltp, Some(FIRST_TRADE + 3));
    assert_eq!(day.fills[0].spread_slippage, Some(888 * 65));
}

#[test]
fn an_entry_waiting_for_oi_takes_the_first_trade_it_sees_while_waiting() {
    let mut script = Script::default();
    let mut sim = sim(Model::NEXT_TOUCH);
    untraded_open(&mut script, Some(2));
    for k in 0..=4 {
        script.trading(pe(), OPEN + k, 0, if k < 2 { 0 } else { 75 * k });
    }
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(pe(), 1, Side::Sell, FillReason::Entry))
        .unwrap();
    step(&script, &mut sim, OPEN + 1..=OPEN + 8);
    let day = sim.close_day();
    let fill = &day.fills[0];
    assert_eq!(fill.ts, ((OPEN + 5) * 1000) as i64);
    assert_eq!(fill.decision.ltp, Some(FIRST_TRADE + 2));
    assert_eq!(fill.spread_slippage, Some(887 * 65));
}

#[test]
fn an_entry_and_exit_before_the_first_trade_are_both_measured_against_it() {
    let mut script = Script::default();
    let mut sim = sim(Model::NEXT_TOUCH);
    untraded_open(&mut script, Some(6));
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(pe(), 1, Side::Sell, FillReason::Entry))
        .unwrap();
    step(&script, &mut sim, OPEN + 1..=OPEN + 2);
    sim.exit(&script, OPEN + 2, 1, FillReason::StopLoss)
        .unwrap();
    step(&script, &mut sim, OPEN + 3..=OPEN + 5);
    assert_eq!(sim.spread_slippage(), Some(0));
    step(&script, &mut sim, OPEN + 6..=OPEN + 8);
    let day = sim.close_day();
    let seen = FIRST_TRADE + 6;
    let (entry, exit) = ((seen - 38_000) * 65, (38_400 - seen) * 65);
    assert_eq!(day.fills[0].spread_slippage, Some(entry));
    assert_eq!(day.fills[1].spread_slippage, Some(exit));
    assert_eq!(day.trades[0].spread_slippage, Some(entry + exit));
    assert_eq!(day.totals.spread_slippage, Some(entry + exit));
}

#[test]
fn a_leg_that_never_trades_leaves_its_slippage_unknown_and_says_so() {
    let mut script = Script::default();
    let mut sim = sim(Model::NEXT_TOUCH);
    untraded_open(&mut script, None);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(pe(), 1, Side::Sell, FillReason::Entry))
        .unwrap();
    step(&script, &mut sim, OPEN + 1..=OPEN + 8);
    let day = sim.close_day();
    assert_eq!(day.fills[0].decision.ltp, None);
    assert_eq!(day.fills[0].spread_slippage, None);
    assert_eq!(day.totals.spread_slippage, None);
    let event = day
        .events
        .iter()
        .find(|event| event.kind == "seen_price_unknown")
        .unwrap();
    assert_eq!(event.leg, Some(1));
}
