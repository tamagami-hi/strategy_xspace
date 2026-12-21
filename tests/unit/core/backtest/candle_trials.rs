use super::*;
use crate::backtest::input::{AdminRows, Extras, RunError, RunInput};
use crate::backtest::ohlc_support::{
    OhlcBench, THURSDAY, WEDNESDAY, candles, entering_on, ohlc_fields, put_credit, run_week,
};
use crate::backtest::support::{files_in, read_only, strategy};
use crate::backtest::trials::{Trial, trial_document};
use crate::candles::path::PathOrder;
use crate::metrics::report::METRICS_FILE;
use crate::spec::document::Document;
use crate::spec::values::{ParamValue, ParamValues};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use tempfile::{TempDir, tempdir};

fn swept() -> Document {
    let mut spec = put_credit();
    spec["parameters"] = json!({
        "sl_pct": { "value": 30, "sweep": { "from": 10, "to": 30, "step": 10 } }
    });
    spec["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": { "param": "sl_pct" } });
    read_only(&spec)
}

fn sl(value: ParamValue) -> ParamValues {
    BTreeMap::from([("sl_pct".to_string(), value)])
}

fn number(pct: &str) -> ParamValues {
    sl(ParamValue::Number(pct.to_string()))
}

fn bytes_of(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files = files_in(folder);
    files.sort();
    files
        .into_iter()
        .map(|file| {
            let bytes = fs::read(folder.join(&file)).unwrap();
            (file, bytes)
        })
        .collect()
}

struct Ran {
    folders: Vec<TempDir>,
    seen: Vec<(usize, u32)>,
    result: Result<(), RunError>,
}

fn run(
    bench: &OhlcBench,
    document: &Document,
    picks: &[ParamValues],
    embargo: Option<usize>,
) -> Ran {
    run_on(bench, document, picks, (embargo, 1))
}

fn run_on(
    bench: &OhlcBench,
    document: &Document,
    picks: &[ParamValues],
    (embargo, threads): (Option<usize>, usize),
) -> Ran {
    let root = run_week();
    let fields = ohlc_fields(WEDNESDAY, THURSDAY);
    let catalogue = bench.catalogue(&root, &fields);
    let scratch = tempdir().unwrap();
    let folders: Vec<TempDir> = picks.iter().map(|_| tempdir().unwrap()).collect();
    let trials: Vec<Trial<'_>> = picks
        .iter()
        .zip(&folders)
        .map(|(values, folder)| Trial {
            values,
            folder: folder.path(),
        })
        .collect();
    let input = RunInput {
        document,
        strategy: strategy(),
        fields,
        brokerage: None,
        archive: &bench.archive,
        tables: AdminRows {
            sessions: &bench.sessions,
            lot_sizes: &bench.lot_sizes,
            charges: &bench.charges,
            holidays: &bench.holidays,
            ticks: &[],
        },
        catalogue: &catalogue,
        folder: scratch.path(),
        store: None,
    };
    let extras = Extras {
        risk_free_rates: &bench.rates,
        embargo,
        ..Extras::default()
    };
    let mut seen = Vec::new();
    let result = run_trials_on_candles(
        &input,
        &candles(&root, PathOrder::Adverse),
        &extras,
        &trials,
        threads,
        (&mut |_| {}, &mut |index, summary| {
            seen.push((index, summary.days_total))
        }),
        &AtomicBool::new(false),
    );
    Ran {
        folders,
        seen,
        result,
    }
}

#[test]
fn each_candle_trial_writes_byte_for_byte_the_ohlc_run_of_its_own_values() {
    let bench = OhlcBench::new();
    let document = swept();
    let picks = ["10", "30"].map(number);
    let ran = run(&bench, &document, &picks, None);
    ran.result.unwrap();
    assert_eq!(ran.seen, [(0, 2), (1, 2)]);
    let root = run_week();
    let fields = ohlc_fields(WEDNESDAY, THURSDAY);
    for (values, folder) in picks.iter().zip(&ran.folders) {
        let alone = trial_document(&document, values).unwrap();
        let (own, result) = bench.run(&alone, fields, &candles(&root, PathOrder::Adverse));
        result.unwrap();
        let written = bytes_of(folder.path());
        assert!(!written.is_empty());
        assert_eq!(written, bytes_of(own.path()), "{values:?}");
    }
}

#[test]
fn a_trial_reads_the_earlier_sessions_as_its_own_run_does() {
    let bench = OhlcBench::new();
    let mut spec = entering_on(
        r#"time >= 09:30:00 and spot > 0 and bar(spot, "1d").high - bar(spot, "1d").low > param("range")"#,
    );
    spec["parameters"] = json!({
        "range": { "value": 300, "sweep": { "values": [300, 400] } }
    });
    let document = read_only(&spec);
    let range = |rupees: &str| {
        let value = ParamValue::Number(rupees.to_string());
        BTreeMap::from([("range".to_string(), value)])
    };
    let picks = ["300", "400"].map(range);
    let ran = run_on(&bench, &document, &picks, (None, 2));
    ran.result.unwrap();
    let root = run_week();
    let fields = ohlc_fields(WEDNESDAY, THURSDAY);
    let mut fills = Vec::new();
    for (values, folder) in picks.iter().zip(&ran.folders) {
        let alone = trial_document(&document, values).unwrap();
        let on = candles(&root, PathOrder::Adverse);
        let (own, result) = bench.run(&alone, fields, &on);
        result.unwrap();
        assert_eq!(bytes_of(folder.path()), bytes_of(own.path()), "{values:?}");
        fills.push(bench.fills(&alone, fields, &on).len());
    }
    assert_eq!(fills, [2, 0]);
}

#[test]
fn a_window_on_candles_counts_its_held_out_trades_as_a_per_second_window_does() {
    let bench = OhlcBench::new();
    let document = swept();
    let picks = [number("30")];
    let windowed = run(&bench, &document, &picks, Some(0));
    windowed.result.as_ref().unwrap();
    let metrics = |ran: &Ran| -> Value {
        let path = ran.folders[0].path().join(METRICS_FILE);
        assert!(path.is_file(), "{path:?}");
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    };
    assert_eq!(metrics(&windowed)["trades_dropped"], 0);
    let whole = run(&bench, &document, &picks, None);
    whole.result.as_ref().unwrap();
    assert_eq!(metrics(&whole)["trades_dropped"], Value::Null);
}

#[test]
fn a_trial_that_cannot_run_refuses_the_wave_before_any_trial_is_written() {
    let bench = OhlcBench::new();
    let document = swept();
    let picks = [number("30"), sl(ParamValue::Text("wide".to_string()))];
    let ran = run(&bench, &document, &picks, None);
    assert!(
        matches!(ran.result, Err(RunError::Invalid(_))),
        "{:?}",
        ran.result
    );
    assert!(ran.seen.is_empty());
    assert!(files_in(ran.folders[0].path()).is_empty());
}

#[test]
fn a_hold_past_the_window_on_candles_is_purged_and_counted_as_per_second() {
    let bench = OhlcBench::new();
    let mut spec = put_credit();
    spec["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:16:00" });
    spec["timing"]["exit_time"] = Value::Null;
    spec["timing"]["no_reentry_after"] = Value::Null;
    spec["overall_risk"] = Value::Null;
    spec["parameters"] = json!({
        "lots": { "value": 1, "sweep": { "from": 1, "to": 1, "step": 1 } }
    });
    spec["legs"][0]["lots"] = json!({ "param": "lots" });
    let document = read_only(&spec);
    let ran = run(&bench, &document, &[sl_lots()], Some(1));
    ran.result.unwrap();
    let folder = ran.folders[0].path();
    let metrics: Value =
        serde_json::from_slice(&fs::read(folder.join(METRICS_FILE)).unwrap()).unwrap();
    assert_eq!(metrics["trades_dropped"], 2);
    let fills: Vec<crate::results::fills::Fill> =
        crate::results::table::read_table(&folder.join(crate::results::fills::FILLS_FILE)).unwrap();
    let dates: Vec<_> = fills.iter().map(|fill| fill.date).collect();
    assert_eq!(dates, [WEDNESDAY, WEDNESDAY, THURSDAY, THURSDAY]);
}

fn sl_lots() -> ParamValues {
    BTreeMap::from([("lots".to_string(), ParamValue::Number("1".to_string()))])
}

#[test]
fn candle_trials_on_three_threads_write_what_one_thread_writes() {
    let bench = OhlcBench::new();
    let document = swept();
    let picks = ["10", "20", "30"].map(number);
    let alone = run_on(&bench, &document, &picks, (None, 1));
    let shared = run_on(&bench, &document, &picks, (None, 3));
    alone.result.unwrap();
    shared.result.unwrap();
    let mut seen = shared.seen.clone();
    seen.sort_unstable();
    assert_eq!(seen, alone.seen);
    for (one, three) in alone.folders.iter().zip(&shared.folders) {
        let written = bytes_of(three.path());
        assert!(!written.is_empty());
        assert_eq!(written, bytes_of(one.path()));
    }
}

#[test]
fn more_threads_than_trials_run_each_trial_once() {
    let bench = OhlcBench::new();
    let document = swept();
    let ran = run_on(&bench, &document, &[number("30")], (None, 8));
    ran.result.unwrap();
    assert_eq!(ran.seen, [(0, 2)]);
}
