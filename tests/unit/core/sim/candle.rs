use super::*;
use crate::backtest::input::{FillModel, RunError};
use crate::metrics::slippage_split::fill_parts;
use crate::sim::book::Sim;
use crate::sim::day::Day;
use crate::sim::quote::{Instrument, Quotes};
use crate::sim::support::{OPEN, Script, ce, context, order, pe};
use time::Date;
use time::macros::date;

const X: u32 = 50;
const POINT: u64 = 15;
const DATE: Date = date!(2026 - 10 - 28);

fn frame(minute: u64, point: u64) -> u64 {
    OPEN + 60 * minute + 15 * point
}

fn ms(second: u64) -> i64 {
    (second * 1000) as i64
}

fn candle(script: &mut Script, instrument: Instrument, minute: u64, points: [i64; 4]) {
    for (point, price) in (1..=4).zip(points) {
        script.quote(instrument.clone(), frame(minute, point), price, 0, 0);
    }
}

fn sim(slippage_paise: u32, close_second: u64) -> Sim<'static> {
    let mut context = context();
    context.date = DATE;
    context.model = Model::Candle { slippage_paise };
    context.close_second = close_second;
    Sim::new(context, "NIFTY", 1, 1).with_step(POINT)
}

fn walk(sim: &mut Sim<'_>, script: &mut Script, after: u64, to: u64) {
    for now in (after + 15..=to).step_by(15) {
        script.at_now(now);
        sim.fill_pending(&*script, now);
        sim.mark(&*script, now);
    }
}

fn day_of_ce() -> Script {
    let mut script = Script::default();
    candle(&mut script, ce(), 0, [10_000, 9_900, 10_250, 10_200]);
    candle(&mut script, ce(), 1, [10_150, 10_100, 10_600, 10_350]);
    candle(&mut script, ce(), 2, [10_300, 10_250, 10_450, 10_400]);
    script
}

fn sold_then_exited(slippage_paise: u32, reason: FillReason, at: u64) -> Day {
    let mut script = day_of_ce();
    let mut sim = sim(slippage_paise, frame(9, 4));
    let close = frame(0, 4);
    script.at_now(close);
    sim.decide(
        &script,
        close,
        order(ce(), 0, Side::Sell, FillReason::Entry),
    )
    .unwrap();
    walk(&mut sim, &mut script, close, at);
    sim.exit(&script, at, 0, reason).unwrap();
    walk(&mut sim, &mut script, at, frame(2, 4));
    sim.close_day()
}

#[test]
fn an_entry_decided_at_a_close_fills_at_the_next_open_a_sale_below_it_and_a_purchase_above() {
    let mut script = day_of_ce();
    candle(&mut script, pe(), 0, [9_100, 9_200, 8_950, 9_000]);
    candle(&mut script, pe(), 1, [8_900, 9_050, 8_800, 8_850]);
    let mut sim = sim(X, frame(9, 4));
    let close = frame(0, 4);
    script.at_now(close);
    sim.decide(
        &script,
        close,
        order(ce(), 0, Side::Sell, FillReason::Entry),
    )
    .unwrap();
    sim.decide(&script, close, order(pe(), 1, Side::Buy, FillReason::Entry))
        .unwrap();
    assert!(sim.has_pending(0) && !sim.is_open(0));
    walk(&mut sim, &mut script, close, frame(1, 1));
    assert!(sim.is_open(0) && sim.is_open(1));
    let fills = sim.close_day().fills;
    let seen: Vec<_> = fills
        .iter()
        .map(|fill| {
            (
                fill.decision_ts,
                fill.ts,
                fill.fill_price,
                fill.decision.ltp,
            )
        })
        .collect();
    let open = ms(frame(1, 1));
    assert_eq!(
        seen,
        [
            (ms(close), open, 10_150 - 50, Some(10_200)),
            (ms(close), open, 8_900 + 50, Some(9_000)),
        ]
    );
    for fill in &fills {
        assert_eq!(fill.fill_delay_seconds, 0);
        assert_eq!((fill.decision.bid, fill.decision.ask), (None, None));
        assert_eq!(
            (fill.displayed_qty, fill.exceeded_displayed_qty),
            (None, false)
        );
    }
}

#[test]
fn a_condition_stop_target_trail_or_overall_exit_fills_at_its_own_frame_and_a_time_exit_next() {
    let extreme = frame(1, 3);
    for reason in [
        FillReason::Signal,
        FillReason::StopLoss,
        FillReason::Target,
        FillReason::Trail,
        FillReason::OverallSl,
    ] {
        let exit = &sold_then_exited(X, reason, extreme).fills[1];
        assert_eq!(
            (
                exit.decision_ts,
                exit.ts,
                exit.fill_price,
                exit.decision.ltp
            ),
            (ms(extreme), ms(extreme), 10_600 + 50, Some(10_600)),
            "{reason:?}"
        );
        assert_eq!((exit.fill_delay_seconds, exit.reason), (0, reason));
    }
    let time = &sold_then_exited(X, FillReason::TimeExit, extreme).fills[1];
    assert_eq!(
        (
            time.decision_ts,
            time.ts,
            time.fill_price,
            time.decision.ltp
        ),
        (ms(extreme), ms(frame(1, 4)), 10_350 + 50, Some(10_600))
    );
    assert_eq!(time.fill_delay_seconds, 0);
}

#[test]
fn the_seen_price_is_the_decision_frames_and_the_slippage_is_known_whole_but_not_in_parts() {
    let day = sold_then_exited(X, FillReason::StopLoss, frame(1, 3));
    let measured: Vec<_> = day.fills.iter().map(|fill| fill.spread_slippage).collect();
    assert_eq!(
        measured,
        [Some((10_200 - 10_100) * 65), Some((10_650 - 10_600) * 65)]
    );
    for fill in &day.fills {
        let parts = fill_parts(fill);
        assert_eq!((parts.spread, parts.delay), (None, None));
    }
    assert_eq!(day.trades[0].spread_slippage, Some(9_750));
    assert_eq!(day.totals.spread_slippage, Some(9_750));
    assert!(
        day.events
            .iter()
            .all(|event| event.kind != "seen_price_unknown")
    );
}

#[test]
fn a_leg_with_no_price_at_the_frame_it_fills_at_waits_for_its_next_priced_frame() {
    let mut script = day_of_ce();
    candle(&mut script, ce(), 1, [0; 4]);
    candle(&mut script, ce(), 3, [0; 4]);
    candle(&mut script, ce(), 4, [10_700, 10_650, 10_800, 10_750]);
    let mut sim = sim(X, frame(9, 4));
    let close = frame(0, 4);
    script.at_now(close);
    sim.decide(
        &script,
        close,
        order(ce(), 0, Side::Sell, FillReason::Entry),
    )
    .unwrap();
    walk(&mut sim, &mut script, close, frame(1, 4));
    assert!(sim.has_pending(0) && !sim.is_open(0));
    let unpriced = frame(3, 2);
    walk(&mut sim, &mut script, frame(1, 4), unpriced);
    sim.exit(&script, unpriced, 0, FillReason::OverallSl)
        .unwrap();
    walk(&mut sim, &mut script, unpriced, frame(4, 4));
    let fills = sim.close_day().fills;
    let seen: Vec<_> = fills
        .iter()
        .map(|fill| (fill.ts, fill.fill_price, fill.fill_delay_seconds))
        .collect();
    assert_eq!(
        seen,
        [
            (ms(frame(2, 1)), 10_300 - 50, 60),
            (ms(frame(4, 1)), 10_700 + 50, 45),
        ]
    );
    assert_eq!(
        (fills[1].decision.ltp, fills[1].spread_slippage),
        (None, None)
    );
}

#[test]
fn at_the_close_an_entry_still_waiting_is_dropped_and_an_exit_takes_the_last_trade() {
    let mut script = day_of_ce();
    candle(&mut script, pe(), 2, [8_700, 8_750, 8_600, 8_650]);
    let close_second = frame(2, 4);
    let mut sim = sim(X, close_second);
    script.at_now(frame(0, 4));
    sim.decide(
        &script,
        frame(0, 4),
        order(ce(), 0, Side::Sell, FillReason::Entry),
    )
    .unwrap();
    let last = close_second - 15;
    walk(&mut sim, &mut script, frame(0, 4), last);
    sim.exit(&script, last, 0, FillReason::TimeExit).unwrap();
    sim.decide(&script, last, order(pe(), 1, Side::Sell, FillReason::Entry))
        .unwrap();
    let day = sim.close_day();
    assert_eq!(day.fills.len(), 2);
    let exit = &day.fills[1];
    assert_eq!((exit.ts, exit.fill_price), (ms(last), 10_450));
    assert!(exit.unfilled_at_close && !exit.filled_at_decision_touch);
    assert!(day.totals.charges.is_some());
    let said: Vec<(&str, Option<u16>)> = day
        .events
        .iter()
        .filter(|event| event.kind != "order")
        .map(|event| (event.kind.as_str(), event.leg))
        .collect();
    assert_eq!(
        said,
        [
            ("unfilled_at_close", Some(0)),
            ("priced_at_last_trade", Some(0)),
            ("entry_unfilled", Some(1))
        ]
    );
}

#[test]
fn next_bar_open_maps_to_the_candle_model_and_no_touch_model_runs_on_candles() {
    assert_eq!(
        FillModel::NextBarOpen.on_candles(X).unwrap(),
        Model::Candle { slippage_paise: X }
    );
    for model in [FillModel::NextTouch, FillModel::SameTouch, FillModel::Ltp] {
        assert!(
            matches!(model.on_candles(X), Err(RunError::Unsupported(message)) if message.contains(model.name())),
            "{}",
            model.name()
        );
    }
    assert!(FillModel::NextBarOpen.per_second(None).is_err());
    assert!(!Model::Candle { slippage_paise: X }.falls_back_to_decision_touch());
}

#[test]
fn the_models_price_moves_a_sale_down_and_a_purchase_up_by_the_whole_slippage() {
    let cheap = Quote {
        second: frame(0, 1),
        ltp: Some(30),
        bid: None,
        ask: None,
        bid_qty: 0,
        ask_qty: 0,
        oi: None,
        volume: None,
    };
    let model = Model::Candle { slippage_paise: X };
    assert_eq!(model.price(&cheap, Side::Sell), Some((30 - 50, None)));
    assert_eq!(model.price(&cheap, Side::Buy), Some((30 + 50, None)));
}

fn sold_and_bought_back_at(price: i64) -> Day {
    let mut script = day_of_ce();
    candle(&mut script, ce(), 1, [price; 4]);
    let mut sim = sim(X, frame(9, 4));
    let close = frame(0, 4);
    script.at_now(close);
    sim.decide(
        &script,
        close,
        order(ce(), 0, Side::Sell, FillReason::Entry),
    )
    .unwrap();
    walk(&mut sim, &mut script, close, frame(1, 2));
    sim.exit(&script, frame(1, 2), 0, FillReason::StopLoss)
        .unwrap();
    walk(&mut sim, &mut script, frame(1, 2), frame(1, 4));
    sim.close_day()
}

fn floors(day: &Day) -> Vec<(Option<u16>, serde_json::Value)> {
    day.events
        .iter()
        .filter(|event| event.kind == "sale_floored")
        .map(|event| (event.leg, serde_json::from_str(&event.detail).unwrap()))
        .collect()
}

fn prices(day: &Day) -> Vec<(Side, i64)> {
    let fills = day.fills.iter();
    fills.map(|fill| (fill.side, fill.fill_price)).collect()
}

#[test]
fn a_candle_sale_its_slippage_would_take_under_5_paise_fills_at_5_paise_and_says_so() {
    let day = sold_and_bought_back_at(30);
    assert_eq!(prices(&day), [(Side::Sell, 5), (Side::Buy, 30 + X as i64)]);
    let said = serde_json::json!({
        "fill_id": day.fills[0].fill_id,
        "unfloored_paise": 30 - 50,
        "tick_paise": 5,
        "tick_source": "nse_rule",
        "tick_note": "NSE's rule, its start date not known",
    });
    assert_eq!(floors(&day), [(Some(0), said)]);
}

#[test]
fn a_candle_sale_at_or_above_5_paise_after_its_slippage_is_unchanged() {
    for price in [55, 60, 10_150] {
        let day = sold_and_bought_back_at(price);
        let moved = price - X as i64;
        assert_eq!(
            prices(&day),
            [(Side::Sell, moved), (Side::Buy, price + X as i64)]
        );
        assert_eq!(floors(&day), []);
    }
}

#[path = "candle_ticks.rs"]
mod ticks;

#[path = "candle_identity.rs"]
mod identity;

#[path = "candle_round.rs"]
mod round;

#[path = "candle_last_trade.rs"]
mod last_trade;
