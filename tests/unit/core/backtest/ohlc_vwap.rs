use crate::backtest::ohlc_support::{
    OhlcBench, THURSDAY, candles, entering_on, ohlc_fields, put_credit, run_week,
};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;

const MINUTE_VWAP: &str = "VWAP worked from minute candles: each minute's close weighed by its traded volume, seen from its closing frame";

fn ran(condition: &str) -> (Vec<Fill>, Vec<String>) {
    let root = run_week();
    let document = read_only(&entering_on(condition));
    let fields = ohlc_fields(THURSDAY, THURSDAY);
    let (folder, result) =
        OhlcBench::new().run(&document, fields, &candles(&root, PathOrder::Colour));
    let summary = result.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    (fills, summary.metrics.labels)
}

#[test]
fn an_ohlc_run_enters_on_the_straddle_vwap_and_its_basis_says_it_was_worked_from_minutes() {
    let (fills, labels) = ran(r#"straddle("atm") > 1.002 * straddle_vwap("atm")"#);
    assert!(fills.iter().any(|fill| fill.reason == FillReason::Entry));
    assert!(labels.contains(&MINUTE_VWAP.to_string()), "{labels:?}");
}

#[test]
fn a_run_that_reads_no_vwap_keeps_its_basis_as_it_was() {
    let root = run_week();
    let document = read_only(&put_credit());
    let fields = ohlc_fields(THURSDAY, THURSDAY);
    let (_folder, result) =
        OhlcBench::new().run(&document, fields, &candles(&root, PathOrder::Colour));
    let labels = result.unwrap().metrics.labels;
    assert!(!labels.contains(&MINUTE_VWAP.to_string()));
}

#[test]
fn a_vwap_of_derived_bars_is_still_refused_on_candles_as_every_bar_read_is() {
    let root = run_week();
    let document = read_only(&entering_on(
        r#"vwap(bar(option("strike:25000", "CE"), "1m")) > 1"#,
    ));
    let fields = ohlc_fields(THURSDAY, THURSDAY);
    let (_folder, result) =
        OhlcBench::new().run(&document, fields, &candles(&root, PathOrder::Colour));
    let refused = result.unwrap_err().to_string();
    assert!(refused.contains("E_SERIES_FOR_MODE"), "{refused}");
}
