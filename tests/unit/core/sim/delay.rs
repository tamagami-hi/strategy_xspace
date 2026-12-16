use super::*;
use crate::results::fills::{Fill, FillReason};
use crate::sim::book::Sim;
use crate::sim::intent::{Intent, TriggerOn};
use crate::sim::support::{CLOSE, OPEN, Script, ce, context, order};

fn sim(delay_seconds: u64) -> Sim<'static> {
    let mut context = context();
    context.model = Model::Touch { delay_seconds };
    Sim::new(context, "NIFTY", 1, 1)
}

fn ms(second: u64) -> i64 {
    (second * 1000) as i64
}

fn every_second(script: &mut Script, seconds: &[u64]) {
    for &k in seconds {
        let bid = 10_150 - 10 * k as i64;
        script.quote(ce(), OPEN + k, bid + 20, bid, bid + 40);
    }
}

fn sold_after(delay_seconds: u64, captured: &[u64]) -> Fill {
    let mut script = Script::default();
    every_second(&mut script, captured);
    let mut sim = sim(delay_seconds);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(ce(), 0, Side::Sell, FillReason::Entry))
        .unwrap();
    for now in OPEN + 1..=OPEN + 9 {
        script.at_now(now);
        sim.fill_pending(&script, now);
    }
    sim.close_day().fills[0].clone()
}

#[test]
fn an_order_decided_at_t_fills_at_the_touch_of_t_plus_its_delay() {
    let captured: Vec<u64> = (0..=9).collect();
    for (delay, bid) in [(0, 10_150), (1, 10_140), (2, 10_130), (5, 10_100)] {
        let fill = sold_after(delay, &captured);
        assert_eq!(
            (
                fill.decision_ts,
                fill.ts,
                fill.fill_price,
                fill.fill_delay_seconds
            ),
            (ms(OPEN), ms(OPEN + delay), bid, 0),
            "delay {delay}"
        );
        assert_eq!(fill.decision.ltp, Some(10_170), "delay {delay}");
        assert_eq!(fill.spread_slippage, Some((10_170 - bid) * 65));
    }
}

#[test]
fn across_a_gap_a_delayed_order_fills_at_the_next_captured_second_and_says_how_long() {
    let captured = [0, 1, 4, 8];
    for (delay, at, bid, late) in [(1, 1, 10_140, 0), (2, 4, 10_110, 2), (5, 8, 10_070, 3)] {
        let fill = sold_after(delay, &captured);
        assert_eq!(
            (fill.ts, fill.fill_price, fill.fill_delay_seconds),
            (ms(OPEN + at), bid, late),
            "delay {delay}"
        );
    }
}

#[test]
fn zero_and_one_are_same_touch_and_next_touch() {
    assert_eq!(Model::Touch { delay_seconds: 0 }, Model::SAME_TOUCH);
    assert_eq!(Model::Touch { delay_seconds: 1 }, Model::NEXT_TOUCH);
    assert_eq!(Model::SAME_TOUCH.latency(), 0);
    assert_eq!(Model::NEXT_TOUCH.latency(), 1);
}

#[test]
fn an_exit_with_no_touch_by_the_close_fills_at_its_decision_touch_under_any_delay() {
    for delay in [1, 2, 5] {
        let mut script = Script::default();
        let mut sim = sim(delay);
        script.quote(ce(), OPEN, 10_170, 10_150, 10_190);
        for k in 1..=delay {
            script.quote(ce(), OPEN + k, 10_160, 10_140, 10_180);
        }
        script.quote(ce(), CLOSE - 3, 9_000, 8_980, 9_020);
        script.at_now(OPEN);
        sim.decide(&script, OPEN, order(ce(), 0, Side::Sell, FillReason::Entry))
            .unwrap();
        for now in OPEN + 1..=OPEN + delay {
            script.at_now(now);
            sim.fill_pending(&script, now);
        }
        assert!(sim.is_open(0), "delay {delay}");
        script.at_now(CLOSE - 3);
        sim.fill_pending(&script, CLOSE - 3);
        sim.exit(&script, CLOSE - 3, 0, FillReason::TimeExit)
            .unwrap();
        for now in CLOSE - 2..CLOSE {
            script.at_now(now);
            sim.fill_pending(&script, now);
        }
        let day = sim.close_day();
        let exit = &day.fills[1];
        assert_eq!(
            (exit.ts, exit.fill_price, exit.filled_at_decision_touch),
            (ms(CLOSE - 3), 9_020, true),
            "delay {delay}"
        );
        assert!(!exit.unfilled_at_close);
    }
}

#[test]
fn a_triggered_stop_waits_its_delay_from_the_trigger() {
    let mut script = Script::default();
    every_second(&mut script, &(0..=9).collect::<Vec<_>>());
    let mut sim = sim(2);
    script.at_now(OPEN);
    let stop = Intent::StopMarket {
        trigger_paise: 10_160,
        on: TriggerOn::Ltp,
    };
    sim.place(
        &script,
        OPEN,
        order(ce(), 0, Side::Sell, FillReason::Entry),
        stop,
    )
    .unwrap();
    for now in OPEN + 1..=OPEN + 9 {
        script.at_now(now);
        sim.fill_pending(&script, now);
    }
    let fill = &sim.close_day().fills[0];
    assert_eq!((fill.ts, fill.fill_price), (ms(OPEN + 3), 10_120));
    assert_eq!(fill.fill_delay_seconds, 0);
}

#[test]
fn an_exit_decided_within_its_delay_of_the_close_fills_at_the_last_touch_before_it() {
    let mut script = Script::default();
    let mut sim = sim(5);
    script.quote(ce(), OPEN, 10_170, 10_150, 10_190);
    for k in 1..=5 {
        script.quote(ce(), OPEN + k, 10_160, 10_140, 10_180);
    }
    script.quote(ce(), CLOSE - 3, 9_000, 8_980, 9_020);
    script.quote(ce(), CLOSE - 2, 8_990, 8_970, 9_010);
    script.quote(ce(), CLOSE - 1, 8_980, 8_960, 9_000);
    script.at_now(OPEN);
    sim.decide(&script, OPEN, order(ce(), 0, Side::Sell, FillReason::Entry))
        .unwrap();
    for now in OPEN + 1..=OPEN + 5 {
        script.at_now(now);
        sim.fill_pending(&script, now);
    }
    script.at_now(CLOSE - 3);
    sim.fill_pending(&script, CLOSE - 3);
    sim.exit(&script, CLOSE - 3, 0, FillReason::TimeExit)
        .unwrap();
    for now in CLOSE - 2..CLOSE {
        script.at_now(now);
        sim.fill_pending(&script, now);
    }
    let day = sim.close_day();
    let exit = &day.fills[1];
    assert_eq!(
        (
            exit.decision_ts,
            exit.ts,
            exit.fill_price,
            exit.filled_at_decision_touch,
            exit.unfilled_at_close,
            exit.fill_delay_seconds
        ),
        (ms(CLOSE - 3), ms(CLOSE - 1), 9_000, false, false, 0)
    );
    let said: Vec<(&str, &str)> = day
        .events
        .iter()
        .map(|event| (event.kind.as_str(), event.detail.as_str()))
        .filter(|(kind, _)| kind.starts_with("filled_"))
        .collect();
    assert_eq!(
        said,
        [(
            "filled_before_its_delay",
            r#"{"delay_seconds":5,"waited_seconds":2}"#
        )]
    );
}
