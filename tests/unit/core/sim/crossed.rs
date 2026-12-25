use super::*;
use crate::results::fills::Side;
use crate::sim::support::{OPEN, Script, ce, context, order};

fn sim() -> Sim<'static> {
    Sim::new(context(), "NIFTY", 1, 1)
}

fn crossed_events(events: &[crate::results::events::Event]) -> Vec<String> {
    events
        .iter()
        .filter(|event| event.kind == "touch_crossed")
        .map(|event| event.detail.clone())
        .collect()
}

#[test]
fn a_buy_never_fills_at_an_ask_below_the_bid_and_waits_for_the_next_sound_touch() {
    let mut script = Script::default();
    let mut sim = sim();
    script.quote(ce(), OPEN, 520, 500, 540);
    script.quote(ce(), OPEN + 1, 520, 600, 450);
    script.quote(ce(), OPEN + 2, 520, 600, 420);
    script.quote(ce(), OPEN + 3, 530, 510, 550);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(ce(), 0, Side::Buy, FillReason::Entry))
        .unwrap();
    for now in OPEN + 1..=OPEN + 3 {
        script.at_now(now);
        sim.fill_pending(&script, now);
    }
    let day = sim.close_day();
    assert_eq!(day.fills.len(), 1);
    assert_eq!(day.fills[0].fill_price, 550);
    assert_eq!(day.fills[0].ts, ((OPEN + 3) * 1000) as i64);
    assert_eq!(day.fills[0].fill_delay_seconds, 2);
    assert_eq!(
        crossed_events(&day.events),
        [r#"{"ask_paise":450,"bid_paise":600,"second":1793158201}"#]
    );
}

#[test]
fn an_exit_at_the_close_never_takes_a_crossed_decision_touch() {
    let mut script = Script::default();
    let mut sim = sim();
    script.quote(ce(), OPEN, 520, 500, 540);
    script.quote(ce(), OPEN + 1, 520, 500, 540);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(ce(), 0, Side::Buy, FillReason::Entry))
        .unwrap();
    script.at_now(OPEN + 1);
    sim.fill_pending(&script, OPEN + 1);
    script.quote(ce(), OPEN + 2, 520, 600, 450);
    script.at_now(OPEN + 2);
    sim.exit(&script, OPEN + 2, 0, FillReason::TimeExit)
        .unwrap();
    sim.mark(&script, OPEN + 2);
    script.at_now(OPEN + 3);
    sim.fill_pending(&script, OPEN + 3);
    let day = sim.close_day();
    assert_eq!(day.fills.len(), 2);
    assert!(!day.fills[1].filled_at_decision_touch);
    assert!(day.fills[1].unfilled_at_close);
}

#[test]
fn under_the_ltp_model_a_crossed_touch_refuses_no_fill_and_is_not_counted() {
    let mut script = Script::default();
    let mut sim = Sim::new(
        crate::sim::order::Context {
            model: Model::Ltp,
            ..context()
        },
        "NIFTY",
        1,
        1,
    );
    script.quote(ce(), OPEN, 520, 600, 450);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(ce(), 0, Side::Buy, FillReason::Entry))
        .unwrap();
    sim.fill_pending(&script, OPEN);
    let day = sim.close_day();
    assert_eq!(day.fills.len(), 1);
    assert_eq!(day.fills[0].fill_price, 520);
    assert_eq!(crossed_events(&day.events), Vec::<String>::new());
}
