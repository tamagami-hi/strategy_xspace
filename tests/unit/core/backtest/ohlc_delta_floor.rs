use super::delta_tests::{
    CE, CENTRE, PE, RATE, delta_sell, edited_day, kinds, seen, set_delta, sold, stepped_on,
};
use super::tests::stepped_outcome;
use crate::backtest::ohlc_support::OhlcBench;
use crate::candles::frame::{Cell, DELTA};
use crate::results::fills::FillReason;
use crate::spec::document::Document;
use crate::spec::series::BarTimeframe;
use serde_json::json;
use std::collections::BTreeSet;
use time::macros::time;

const FLOOR: i64 = 5_000;
const BLIND: usize = 8;

fn fyers_delta(k: usize, put: bool) -> f64 {
    let away = 0.06 * (k as f64 - CENTRE as f64);
    if put { -(0.5 + away) } else { 0.5 - away }
}

fn priced(cell: &mut Cell, price: i64) {
    cell.open = price;
    cell.high = price;
    cell.low = price;
    cell.close = price;
}

fn call_under_its_floor_then_blind_then_rich(m: usize, k: usize, put: bool, cell: &mut Cell) {
    set_delta(cell, fyers_delta(k, put));
    match (put, m) {
        (true, _) => {}
        (false, BLIND) => cell.flags = 0,
        (false, m) if m < BLIND => priced(cell, 4_000),
        (false, _) => priced(cell, 6_000),
    }
}

#[test]
fn on_candles_a_floored_leg_waits_through_a_minute_with_no_candle_for_its_strikes() {
    let document = delta_sell(|json| {
        json["legs"][0]["strike"]["min_premium_paise"] = json!(FLOOR);
    });
    let ((fills, events, _), _) = stepped_on(
        &[RATE],
        &document,
        call_under_its_floor_then_blind_then_rich,
    );
    let put = sold(
        time!(09:20:00),
        time!(09:20:15),
        PE,
        CENTRE - 3,
        FillReason::Entry,
    );
    let call = sold(
        time!(09:25:00),
        time!(09:25:15),
        CE,
        CENTRE + 3,
        FillReason::Entry,
    );
    assert_eq!(seen(&fills), [put, call]);
    assert_eq!(kinds(&events, "unresolved_leg"), 0, "{events:?}");
    assert_eq!(kinds(&events, "under_min_premium"), 1, "{events:?}");
}

fn rates_named(document: &Document, edit: impl Fn(usize, usize, bool, &mut Cell)) -> BTreeSet<i64> {
    let mut bench = OhlcBench::new();
    bench.rates = vec![RATE];
    let minute = edited_day(&bench, document, edit);
    let outcome = stepped_outcome(&bench, document, &minute, BarTimeframe::M1);
    outcome.rows.risk_free_rates
}

#[test]
fn a_candle_run_names_the_rate_only_when_a_computed_delta_used_it() {
    let document = delta_sell(|_| {});
    let all_fyers =
        |_: usize, k: usize, put: bool, cell: &mut Cell| set_delta(cell, fyers_delta(k, put));
    assert_eq!(rates_named(&document, all_fyers), BTreeSet::new());
    let one_gap = |m: usize, k: usize, put: bool, cell: &mut Cell| {
        all_fyers(m, k, put, cell);
        if (k, put) == (0, false) {
            cell.flags &= !DELTA;
        }
    };
    assert_eq!(rates_named(&document, one_gap), BTreeSet::from([RATE.id]));
}
