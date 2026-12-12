use crate::backtest::input::{RunError, RunFields};
use crate::backtest::ohlc_support::{
    MONDAY, OhlcBench, THURSDAY, WEDNESDAY, candles, ohlc_fields, put_credit, run_week,
};
use crate::backtest::support::{files_in, read_only};
use crate::candles::path::PathOrder;
use crate::spec::series::{BarTimeframe, DataMode};
use crate::tables::{InstrumentKind, LotSizeRow};
use serde_json::{Value, json};
use time::macros::date;

fn refused(bench: &OhlcBench, document: Value, fields: RunFields) -> RunError {
    let root = run_week();
    let document = read_only(&document);
    let (folder, result) = bench.run(&document, fields, &candles(&root, PathOrder::Colour));
    assert!(
        files_in(folder.path()).is_empty(),
        "{:?}",
        files_in(folder.path())
    );
    result.unwrap_err()
}

fn codes(error: &RunError) -> Vec<(&'static str, Option<String>)> {
    match error {
        RunError::NotBacktestable(reasons) => reasons
            .iter()
            .map(|reason| (reason.code, reason.fields.get("expiry").cloned()))
            .collect(),
        other => panic!("not refused by the catalogue: {other}"),
    }
}

fn unsupported(error: &RunError) -> &str {
    match error {
        RunError::Unsupported(message) => message,
        other => panic!("not refused as unsupported: {other}"),
    }
}

#[test]
fn a_range_without_a_chain_day_is_refused_with_no_days() {
    let fields = ohlc_fields(date!(2026 - 08 - 01), date!(2026 - 08 - 02));
    let error = refused(&OhlcBench::new(), put_credit(), fields);
    assert_eq!(codes(&error), [("no_days", None)]);
}

#[test]
fn a_chain_expiry_without_a_lot_row_is_refused_naming_it() {
    let mut bench = OhlcBench::new();
    bench.lot_sizes = vec![LotSizeRow {
        id: 1,
        underlying: "NIFTY".to_string(),
        instrument_kind: InstrumentKind::IndexOption,
        lot_size: 65,
        first_expiry: date!(2026 - 08 - 04),
        verified: false,
    }];
    let error = refused(&bench, put_credit(), ohlc_fields(MONDAY, THURSDAY));
    assert_eq!(
        codes(&error),
        [("no_lot_size", Some("2026-07-28".to_string()))]
    );
}

#[test]
fn no_charge_row_on_the_first_day_is_refused() {
    let mut bench = OhlcBench::new();
    bench.charges.clear();
    let error = refused(&bench, put_credit(), ohlc_fields(WEDNESDAY, THURSDAY));
    assert_eq!(codes(&error), [("no_charge_rate", None)]);
}

#[test]
fn no_session_on_the_first_day_is_refused() {
    let mut bench = OhlcBench::new();
    bench.sessions.clear();
    let error = refused(&bench, put_credit(), ohlc_fields(WEDNESDAY, THURSDAY));
    assert_eq!(codes(&error), [("no_session", None)]);
}

#[test]
fn a_hybrid_run_is_refused() {
    let fields = RunFields {
        data_mode: DataMode::Hybrid,
        ..ohlc_fields(WEDNESDAY, THURSDAY)
    };
    let error = refused(&OhlcBench::new(), put_credit(), fields);
    assert!(unsupported(&error).starts_with("a hybrid run"), "{error}");
}

#[test]
fn a_day_timeframe_is_refused_naming_its_files() {
    let fields = RunFields {
        bar_timeframe: Some(BarTimeframe::D1),
        ..ohlc_fields(WEDNESDAY, THURSDAY)
    };
    let error = refused(&OhlcBench::new(), put_credit(), fields);
    assert!(unsupported(&error).contains("bar_timeframe 1d"), "{error}");
    assert!(
        unsupported(&error).contains("one file per instrument"),
        "{error}"
    );
}

#[test]
fn a_held_strategy_is_refused() {
    let mut document = put_credit();
    document["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:20:00" });
    document["timing"]["exit_time"] = Value::Null;
    let error = refused(
        &OhlcBench::new(),
        document,
        ohlc_fields(WEDNESDAY, THURSDAY),
    );
    assert!(
        unsupported(&error).contains("BTST or positional"),
        "{error}"
    );
}

#[test]
fn a_document_reading_atm_iv_without_an_iv_form_is_refused() {
    let mut document = put_credit();
    document["exit_conditions"] = json!([{ "exit": "all", "expr": "atm_iv > 0.5" }]);
    let error = refused(
        &OhlcBench::new(),
        document,
        ohlc_fields(WEDNESDAY, THURSDAY),
    );
    assert!(unsupported(&error).contains("candles.iv"), "{error}");
}

#[test]
fn a_fill_delay_is_refused() {
    let fields = RunFields {
        fill_delay_seconds: Some(1),
        ..ohlc_fields(WEDNESDAY, THURSDAY)
    };
    let error = refused(&OhlcBench::new(), put_credit(), fields);
    assert!(unsupported(&error).contains("fill delay"), "{error}");
}
