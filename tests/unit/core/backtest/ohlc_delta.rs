use super::tests::{Ran, stepped, the_same};
use crate::backtest::candle::CandleRun;
use crate::backtest::candle_replay::{MinuteAsk, MinuteDay, minute_day};
use crate::backtest::candle_sources::path_source_on;
use crate::backtest::input::FillModel;
use crate::backtest::ohlc_support::{
    OhlcBench, WEDNESDAY, candles, leg, ohlc_fields, put_credit, run_week,
};
use crate::backtest::support::read_only;
use crate::candles::close_greeks::CloseGreeks;
use crate::candles::delta::DeltaForm;
use crate::candles::frame::{Cell, DELTA};
use crate::candles::path::PathOrder;
use crate::clock::unix_second;
use crate::market_table::minutes::Pricing;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason, Side};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::series::BarTimeframe;
use crate::tables::RiskFreeRateRow;
use serde_json::{Value, json};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::Time;
use time::macros::{date, time};

const BASE: i64 = 2_500_000;
const STEP: i64 = 5_000;
pub(super) const CENTRE: usize = 5;
pub(super) const TARGET: f64 = 0.32;
const BETWEEN: f64 = 0.295;
pub(super) const CE: u16 = 0;
pub(super) const PE: u16 = 1;
const ENTERED: i64 = 4_800 - 50;
pub(super) const RATE: RiskFreeRateRow = RiskFreeRateRow {
    id: 7,
    effective_from: date!(2026 - 01 - 01),
    rate_ppb: 55_000_000,
};
const NO_RATE: &str = "no_risk_free_rate";

pub(super) type Seen = (i64, i64, u16, u32, Side, FillReason);

fn strike(k: usize) -> u32 {
    (BASE + STEP * (k as i64 - CENTRE as i64)) as u32
}

fn at(clock: Time) -> i64 {
    (unix_second(WEDNESDAY, clock) * 1_000) as i64
}

pub(super) fn delta_sell(edit: impl FnOnce(&mut Value)) -> Document {
    let mut json = put_credit();
    let by_delta = json!({ "type": "closest_delta", "target": TARGET });
    let option = |side: &str| json!({ "type": "option", "side": side });
    json["legs"] = json!([
        leg("ce", option("CE"), "sell", by_delta.clone()),
        leg("pe", option("PE"), "sell", by_delta),
    ]);
    json["overall_risk"] = Value::Null;
    edit(&mut json);
    read_only(&json)
}

pub(super) fn delta_level(value: f64) -> Value {
    json!({ "type": "delta", "value": value })
}

pub(super) fn seen(fills: &[Fill]) -> Vec<Seen> {
    fills
        .iter()
        .filter(|fill| fill.reason != FillReason::TimeExit)
        .map(|fill| {
            let strike = fill.key.strike_paise();
            let at = (fill.decision_ts, fill.ts, fill.leg);
            (at.0, at.1, at.2, strike, fill.side, fill.reason)
        })
        .collect()
}

pub(super) fn sold(decided: Time, filled: Time, leg: u16, k: usize, reason: FillReason) -> Seen {
    (at(decided), at(filled), leg, strike(k), Side::Sell, reason)
}

pub(super) fn bought(decided: Time, filled: Time, leg: u16, k: usize, reason: FillReason) -> Seen {
    (at(decided), at(filled), leg, strike(k), Side::Buy, reason)
}

pub(super) fn entries(call: usize, put: usize) -> Vec<Seen> {
    let (decided, filled) = (time!(09:20:00), time!(09:20:15));
    vec![
        sold(decided, filled, CE, call, FillReason::Entry),
        sold(decided, filled, PE, put, FillReason::Entry),
    ]
}

pub(super) fn kinds(events: &[Event], kind: &str) -> usize {
    events.iter().filter(|event| event.kind == kind).count()
}

pub(super) fn set_delta(cell: &mut Cell, delta: f64) {
    cell.greeks[1] = delta;
    cell.flags |= DELTA;
}

pub(super) fn edited_day(
    bench: &OhlcBench,
    document: &Document,
    edit: impl Fn(usize, usize, bool, &mut Cell),
) -> MinuteDay {
    edited_day_by(bench, document, DeltaForm::Fyers, edit)
}

pub(super) fn edited_day_by(
    bench: &OhlcBench,
    document: &Document,
    delta: DeltaForm,
    edit: impl Fn(usize, usize, bool, &mut Cell),
) -> MinuteDay {
    let root = run_week();
    let on = CandleRun {
        delta,
        ..candles(&root, PathOrder::Adverse)
    };
    let ask = MinuteAsk {
        document,
        candles: on,
        bar: Some(BarTimeframe::M1),
        fill: (FillModel::NextBarOpen, None),
        sessions: &bench.sessions,
        risk_free_rates: &bench.rates,
        date: WEDNESDAY,
        ticks: &[],
        holidays: &bench.holidays,
        splits: &[],
    };
    let minute = minute_day(&ask, None, &AtomicBool::new(false)).unwrap();
    let source = path_source_on(document, &on, Some(BarTimeframe::M1), &bench.sessions).unwrap();
    let mut chain = source.read(WEDNESDAY).unwrap();
    for (m, frame) in chain.reading.frames.iter_mut().enumerate() {
        for (k, cell) in frame.calls.iter_mut().enumerate() {
            edit(m, k, false, cell);
        }
        for (k, cell) in frame.puts.iter_mut().enumerate() {
            edit(m, k, true, cell);
        }
    }
    MinuteDay {
        day: Arc::new(source.walk(&chain)),
        ..minute
    }
}

pub(super) fn stepped_on(
    rates: &[RiskFreeRateRow],
    document: &Document,
    edit: impl Fn(usize, usize, bool, &mut Cell),
) -> (Ran, MinuteDay) {
    stepped_by(rates, document, DeltaForm::Fyers, edit)
}

pub(super) fn stepped_by(
    rates: &[RiskFreeRateRow],
    document: &Document,
    delta: DeltaForm,
    edit: impl Fn(usize, usize, bool, &mut Cell),
) -> (Ran, MinuteDay) {
    let mut bench = OhlcBench::new();
    bench.rates = rates.to_vec();
    let minute = edited_day_by(&bench, document, delta, edit);
    (stepped(&bench, document, &minute, BarTimeframe::M1), minute)
}

#[test]
fn an_ohlc_run_sells_the_strikes_nearest_the_delta_at_the_0920_close_and_fills_at_the_next_open() {
    let root = run_week();
    let document = delta_sell(|_| {});
    let fields = ohlc_fields(WEDNESDAY, WEDNESDAY);
    let bench = OhlcBench::new();
    let (folder, result) = bench.run(&document, fields, &candles(&root, PathOrder::Adverse));
    assert!(result.is_ok(), "{result:?}");
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    assert_eq!(seen(&fills), entries(CENTRE + 2, CENTRE - 2));
    let prices: Vec<i64> = fills.iter().take(2).map(|fill| fill.fill_price).collect();
    assert_eq!(prices, [ENTERED, ENTERED]);
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    assert_eq!(kinds(&events, NO_RATE), 0, "{events:?}");
    assert_eq!(kinds(&events, "unresolved_leg"), 0, "{events:?}");
}

#[test]
fn a_candle_carrying_fyers_delta_is_read_exactly_by_the_strike_rule_and_the_stop() {
    let document = delta_sell(|json| json["legs"][0]["risk"]["stop_loss"] = delta_level(0.4));
    let far = CENTRE + 3;
    let ((fills, events, _), _) =
        stepped_on(&[RATE], &document, |m, k, put, cell| match (m, k, put) {
            (4, k, false) if k == far => set_delta(cell, 0.3201),
            (12, k, false) if k == far => set_delta(cell, 0.4),
            _ => {}
        });
    let mut expected = entries(far, CENTRE - 2);
    let stopped = (time!(09:28:00), time!(09:28:00));
    expected.push(bought(stopped.0, stopped.1, CE, far, FillReason::StopLoss));
    assert_eq!(seen(&fills), expected);
    assert_eq!(kinds(&events, NO_RATE), 0, "{events:?}");
}

#[test]
fn a_delta_stop_and_a_delta_target_fire_at_the_first_close_that_reaches_them() {
    let document = delta_sell(|json| {
        json["legs"][0]["risk"]["stop_loss"] = delta_level(0.4);
        json["legs"][1]["risk"]["target"] = delta_level(0.1);
    });
    let ((fills, _, _), _) = stepped_on(&[RATE], &document, |m, k, put, cell| match (m, k, put) {
        (12, 7, false) => set_delta(cell, 0.45),
        (20.., 3, true) => set_delta(cell, -0.08),
        _ => {}
    });
    let mut expected = entries(CENTRE + 2, CENTRE - 2);
    let stop = bought(
        time!(09:28:00),
        time!(09:28:00),
        CE,
        CENTRE + 2,
        FillReason::StopLoss,
    );
    let target = bought(
        time!(09:36:00),
        time!(09:36:00),
        PE,
        CENTRE - 2,
        FillReason::Target,
    );
    expected.extend([stop, target]);
    assert_eq!(seen(&fills), expected);
}

#[test]
fn a_delta_stop_is_not_judged_at_the_extreme_frames_of_the_1000_crash_only_at_closes() {
    let document = delta_sell(|json| json["legs"][1]["risk"]["stop_loss"] = delta_level(0.6));
    let ((fills, _, _), _) = stepped_on(&[RATE], &document, |_, _, _, _| {});
    assert_eq!(seen(&fills), entries(CENTRE + 2, CENTRE - 2));
}

#[test]
fn a_delta_strike_reentry_on_candles_waits_for_the_next_close_instead_of_giving_up() {
    let document = delta_sell(|json| {
        json["legs"][0]["risk"]["stop_loss"] = delta_level(0.4);
        json["legs"][0]["reentry"] =
            json!({ "on": "stop_loss", "type": "re_asap", "max_count": 1 });
    });
    let ((fills, events, _), _) = stepped_on(&[RATE], &document, |m, k, put, cell| {
        if (m, k, put) == (12, 7, false) {
            set_delta(cell, 0.45);
        }
    });
    let mut expected = entries(CENTRE + 2, CENTRE - 2);
    expected.extend([
        bought(
            time!(09:28:00),
            time!(09:28:00),
            CE,
            CENTRE + 2,
            FillReason::StopLoss,
        ),
        sold(
            time!(09:29:00),
            time!(09:29:15),
            CE,
            CENTRE + 2,
            FillReason::ReEntry,
        ),
    ]);
    assert_eq!(seen(&fills), expected);
    assert_eq!(kinds(&events, "unresolved_leg"), 0, "{events:?}");
}

pub(super) fn black76_nearest(minute: &MinuteDay, put: bool, target: f64) -> usize {
    let sessions = OhlcBench::new().sessions;
    let pricing = Pricing {
        rates: &[RATE],
        sessions: &sessions,
    };
    let second = unix_second(WEDNESDAY, time!(09:20));
    let greeks = CloseGreeks::at(Arc::clone(&minute.day), second, pricing);
    let side = match put {
        true => crate::archive::chain::columns::Side::Put,
        false => crate::archive::chain::columns::Side::Call,
    };
    let known = (0..=2 * CENTRE).filter_map(|k| Some((k, greeks.greeks(side, k).ok()?.delta)));
    let off = |delta: f64| (delta.abs() - target).abs();
    known
        .min_by(|a, b| off(a.1).total_cmp(&off(b.1)))
        .map(|(k, _)| k)
        .unwrap()
}

#[test]
fn a_candle_without_fyers_delta_takes_black76_from_its_close_before_september_too() {
    assert!(WEDNESDAY < date!(2026 - 09 - 01));
    let document = delta_sell(|json| {
        for leg in 0..2 {
            json["legs"][leg]["strike"]["target"] = json!(BETWEEN);
        }
    });
    let cleared = |_: usize, _: usize, _: bool, cell: &mut Cell| cell.flags &= !DELTA;
    let ((fills, events, _), minute) = stepped_on(&[RATE], &document, cleared);
    let call = black76_nearest(&minute, false, BETWEEN);
    let put = black76_nearest(&minute, true, BETWEEN);
    assert_ne!((call, put), (CENTRE + 3, CENTRE - 3), "FYERS' own nearest");
    assert_eq!(seen(&fills), entries(call, put));
    assert_eq!(kinds(&events, NO_RATE), 0, "{events:?}");
}

#[test]
fn with_no_rate_in_force_a_gap_stays_unknown_and_no_risk_free_rate_is_said_once() {
    let document = delta_sell(|_| {});
    let kept = [(CENTRE + 1, false), (CENTRE + 4, false), (CENTRE - 2, true)];
    let gaps = |_: usize, k: usize, put: bool, cell: &mut Cell| {
        if !kept.contains(&(k, put)) {
            cell.flags &= !DELTA;
        }
    };
    let ((fills, events, _), _) = stepped_on(&[], &document, gaps);
    assert_eq!(seen(&fills), entries(CENTRE + 1, CENTRE - 2));
    assert_eq!(kinds(&events, NO_RATE), 1, "{events:?}");
    assert_eq!(kinds(&events, "unresolved_leg"), 0, "{events:?}");
    let cleared = |_: usize, _: usize, _: bool, cell: &mut Cell| cell.flags &= !DELTA;
    let ((fills, events, _), _) = stepped_on(&[], &document, cleared);
    assert_eq!(seen(&fills), []);
    assert_eq!(kinds(&events, NO_RATE), 1, "{events:?}");
}

#[test]
fn the_minute_replay_of_a_delta_day_equals_its_run_s_day() {
    let document = delta_sell(|json| {
        json["legs"][0]["risk"]["stop_loss"] = delta_level(0.3);
        json["legs"][0]["reentry"] =
            json!({ "on": "stop_loss", "type": "re_asap", "max_count": 2 });
        json["legs"][1]["risk"]["target"] = delta_level(0.4);
    });
    let (fills, _, _) = the_same(&document, WEDNESDAY);
    let of = |leg: u16| -> Vec<FillReason> {
        let own = fills.iter().filter(|fill| fill.leg == leg);
        own.map(|fill| fill.reason).collect()
    };
    let (stop, again) = (FillReason::StopLoss, FillReason::ReEntry);
    let call = [FillReason::Entry, stop, again, stop, again, stop];
    assert_eq!(of(CE), call, "{fills:?}");
    assert_eq!(of(PE), [FillReason::Entry, FillReason::Target], "{fills:?}");
}
