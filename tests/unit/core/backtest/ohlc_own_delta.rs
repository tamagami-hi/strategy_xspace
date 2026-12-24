use super::delta_tests::{
    CE, CENTRE, RATE, black76_nearest, bought, delta_level, delta_sell, edited_day_by, entries,
    kinds, seen, set_delta, stepped_by,
};
use crate::archive::chain::columns::Side;
use crate::backtest::candle::CandleRun;
use crate::backtest::candle_stock::stock_walker_on;
use crate::backtest::ohlc_stock_support::{DAY as STOCK_DAY, sids, stock_bench, stock_catalogue};
use crate::backtest::ohlc_support::{
    OhlcBench, WEDNESDAY, candles, leg, ohlc_fields, on_a_stock, put_credit, run_week,
};
use crate::backtest::record::RUN_FILE;
use crate::backtest::support::read_only;
use crate::candles::close_greeks::CloseGreeks;
use crate::candles::delta::DeltaForm;
use crate::candles::path::PathOrder;
use crate::clock::{Opens, unix_second};
use crate::market_table::minutes::Pricing;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::series::BarTimeframe;
use serde_json::{Value, json};
use std::fs;
use std::sync::Arc;
use time::Time;
use time::macros::time;

const BETWEEN: f64 = 0.295;
const STOP: f64 = 0.4;
const FIRST_BAR: Time = time!(09:15);

fn between() -> Document {
    delta_sell(|json| {
        for leg in 0..2 {
            json["legs"][leg]["strike"]["target"] = json!(BETWEEN);
        }
    })
}

fn ran(document: &Document, delta: DeltaForm) -> (Vec<Fill>, Vec<Event>, Value) {
    let root = run_week();
    let mut bench = OhlcBench::new();
    bench.rates = vec![RATE];
    let on = CandleRun {
        delta,
        ..candles(&root, PathOrder::Adverse)
    };
    let (folder, result) = bench.run(document, ohlc_fields(WEDNESDAY, WEDNESDAY), &on);
    assert!(result.is_ok(), "{result:?}");
    let fills = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let events = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let record: Value =
        serde_json::from_slice(&fs::read(folder.path().join(RUN_FILE)).unwrap()).unwrap();
    (fills, events, record["candles"].clone())
}

fn close_of(m: usize) -> Time {
    let minutes = i64::try_from(m + 1).unwrap();
    FIRST_BAR + time::Duration::minutes(minutes)
}

fn first_close_reaching(document: &Document, k: usize, level: f64) -> Time {
    let bench = OhlcBench::new();
    let minute = edited_day_by(&bench, document, DeltaForm::Black76, |_, _, _, _| {});
    let pricing = Pricing {
        rates: &[RATE],
        sessions: &bench.sessions,
    };
    let reached = |m: &usize| {
        let second = unix_second(WEDNESDAY, close_of(*m));
        let greeks = CloseGreeks::at(Arc::clone(&minute.day), second, pricing);
        greeks
            .greeks(Side::Call, k)
            .is_ok_and(|read| read.delta.abs() >= level)
    };
    (5..375).find(reached).map(close_of).unwrap()
}

#[test]
fn an_ohlc_run_on_our_delta_sells_black76_s_nearest_strikes_where_fyers_two_decimals_pick_others() {
    let document = between();
    let bench = OhlcBench::new();
    let minute = edited_day_by(&bench, &document, DeltaForm::Black76, |_, _, _, _| {});
    let ours = (
        black76_nearest(&minute, false, BETWEEN),
        black76_nearest(&minute, true, BETWEEN),
    );
    let theirs = (CENTRE + 3, CENTRE - 3);
    assert_ne!(ours, theirs, "Black-76 and FYERS' own nearest must differ");
    let (fills, events, _) = ran(&document, DeltaForm::Black76);
    assert_eq!(seen(&fills), entries(ours.0, ours.1));
    assert_eq!(kinds(&events, "no_risk_free_rate"), 0, "{events:?}");
    let (fills, _, _) = ran(&document, DeltaForm::Fyers);
    assert_eq!(seen(&fills), entries(theirs.0, theirs.1));
}

#[test]
fn run_json_names_our_delta_and_leaves_fyers_as_a_run_stored_before_it_reads() {
    let document = between();
    let (_, _, ours) = ran(&document, DeltaForm::Black76);
    let recorded =
        json!({ "path": "adverse", "slippage_paise": 50, "iv": null, "delta": "black76" });
    assert_eq!(ours, recorded);
    let (_, _, theirs) = ran(&document, DeltaForm::Fyers);
    assert_eq!(
        theirs,
        json!({ "path": "adverse", "slippage_paise": 50, "iv": null })
    );
}

#[test]
fn a_delta_stop_on_our_delta_fires_at_the_close_black76_reaches_not_where_fyers_does() {
    let document = delta_sell(|json| json["legs"][0]["risk"]["stop_loss"] = delta_level(STOP));
    let called = CENTRE + 2;
    let fyers_crosses = |m: usize, k: usize, put: bool, cell: &mut crate::candles::frame::Cell| {
        if (m, k, put) == (12, called, false) {
            set_delta(cell, 0.45);
        }
    };
    let stop_at = |at: Time| bought(at, at, CE, called, FillReason::StopLoss);
    let reached = first_close_reaching(&document, called, STOP);
    assert_ne!(
        reached,
        time!(09:28),
        "Black-76 must reach the level elsewhere"
    );
    let ((fills, _, _), _) = stepped_by(&[RATE], &document, DeltaForm::Black76, fyers_crosses);
    let mut ours = entries(called, CENTRE - 2);
    ours.push(stop_at(reached));
    assert_eq!(seen(&fills), ours);
    let ((fills, _, _), _) = stepped_by(&[RATE], &document, DeltaForm::Fyers, fyers_crosses);
    let mut theirs = entries(called, CENTRE - 2);
    theirs.push(stop_at(time!(09:28)));
    assert_eq!(seen(&fills), theirs);
}

#[test]
fn only_a_fyers_run_whose_document_reads_delta_attaches_fyers_delta() {
    let root = run_week();
    let on = |delta| CandleRun {
        delta,
        ..candles(&root, PathOrder::Adverse)
    };
    let reads = delta_sell(|_| {});
    let plain = read_only(&put_credit());
    assert!(!plain.reads_delta());
    assert!(on(DeltaForm::Fyers).reads_fyers_delta(&reads));
    assert!(!on(DeltaForm::Black76).reads_fyers_delta(&reads));
    assert!(!on(DeltaForm::Fyers).reads_fyers_delta(&plain));
}

#[test]
fn a_delta_form_is_named_black76_or_fyers_and_nothing_else() {
    for form in [DeltaForm::Black76, DeltaForm::Fyers] {
        assert_eq!(DeltaForm::from_name(form.name()), Some(form));
    }
    assert_eq!(DeltaForm::Black76.name(), "black76");
    assert_eq!(DeltaForm::Fyers.name(), "fyers");
    assert_eq!(DeltaForm::from_name("black76_frames"), None);
    assert_eq!(DeltaForm::from_name("ours"), None);
}

#[test]
fn a_stock_s_chain_holds_fyers_delta_only_for_a_fyers_run_that_reads_delta() {
    let bench = stock_bench();
    let root = sids();
    let by_delta = json!({ "type": "closest_delta", "target": 0.3 });
    let put = json!({ "type": "option", "side": "PE" });
    let document = read_only(&on_a_stock(
        "INFY",
        json!([leg("pe", put, "sell", by_delta)]),
    ));
    assert!(document.reads_delta());
    let held = |delta| {
        let on = CandleRun {
            delta,
            ..candles(&root, PathOrder::Adverse)
        };
        let walked = (Some(BarTimeframe::M1), bench.sessions.as_slice());
        let walker = stock_walker_on((&document, "INFY"), &on, walked).unwrap();
        walker.open(STOCK_DAY).unwrap().candle_delta().is_some()
    };
    assert!(
        held(DeltaForm::Fyers),
        "a fyers run holds FYERS' delta beside the chain"
    );
    assert!(!held(DeltaForm::Black76), "a black76 run never reads it");
}

#[test]
fn a_stock_s_delta_strike_is_picked_by_black76_from_its_own_chain() {
    let mut bench = stock_bench();
    bench.rates = vec![RATE];
    let root = sids();
    let on = CandleRun {
        delta: DeltaForm::Black76,
        ..candles(&root, PathOrder::Adverse)
    };
    let picked = |target: f64| {
        let by_delta = json!({ "type": "closest_delta", "target": target });
        let put = json!({ "type": "option", "side": "PE" });
        let legs = json!([leg("pe", put, "sell", by_delta)]);
        let document = read_only(&on_a_stock("INFY", legs));
        let fields = ohlc_fields(STOCK_DAY, STOCK_DAY);
        let catalogue = stock_catalogue(&bench, &root, &fields);
        let (folder, result) = bench.run_with_catalogue(&document, fields, &on, &catalogue);
        result.unwrap();
        let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
        let strikes: Vec<u32> = fills.iter().map(|fill| fill.key.strike_paise()).collect();
        strikes
    };
    assert_eq!(picked(0.05), [145_000; 2]);
    assert_eq!(picked(0.5), [155_000; 2]);
}
