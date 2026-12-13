use super::Prefer;
use super::tests::{FIRST_SECOND_DAY, HybridBench, fills_of, hybrid_fields};
use crate::backtest::input::RunError;
use crate::backtest::ohlc_support::{FRIDAY, put_credit};
use crate::backtest::support::{files_in, read_only};
use crate::backtest::trials::{Trial, trial_document};
use crate::metrics::report::METRICS_FILE;
use crate::spec::document::Document;
use crate::spec::values::{ParamValue, ParamValues};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use tempfile::{TempDir, tempdir};
use time::Date;
use time::macros::date;

const SECOND_ARCHIVE_DAY: Date = date!(2026 - 10 - 20);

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

fn folders(count: usize) -> Vec<TempDir> {
    (0..count).map(|_| tempdir().unwrap()).collect()
}

fn trials<'a>(picks: &'a [ParamValues], folders: &'a [TempDir]) -> Vec<Trial<'a>> {
    picks
        .iter()
        .zip(folders)
        .map(|(values, folder)| Trial {
            values,
            folder: folder.path(),
        })
        .collect()
}

fn metrics_of(folder: &Path) -> Value {
    serde_json::from_slice(&fs::read(folder.join(METRICS_FILE)).unwrap()).unwrap()
}

#[test]
fn each_hybrid_trial_writes_byte_for_byte_the_hybrid_run_of_its_own_values_either_type_first() {
    let bench = HybridBench::new();
    let document = swept();
    let picks = ["10", "30"].map(number);
    let fields = hybrid_fields(FRIDAY, SECOND_ARCHIVE_DAY);
    for prefer in Prefer::ALL {
        let written = folders(picks.len());
        let (seen, result) =
            bench.trials((&document, fields, prefer), &trials(&picks, &written), None);
        result.unwrap();
        assert_eq!(seen, [(0, 3), (1, 3)], "{prefer:?}");
        for (values, folder) in picks.iter().zip(&written) {
            let alone = trial_document(&document, values).unwrap();
            let (own, result) = bench.run_first(&alone, fields, prefer);
            result.unwrap();
            let trial = bytes_of(folder.path());
            assert!(!trial.is_empty());
            assert_eq!(trial, bytes_of(own.path()), "{prefer:?} {values:?}");
        }
    }
}

#[test]
fn a_hybrid_trial_that_cannot_run_refuses_the_wave_before_any_trial_is_written() {
    let bench = HybridBench::new();
    let document = swept();
    let picks = [number("30"), sl(ParamValue::Text("wide".to_string()))];
    let written = folders(picks.len());
    let fields = hybrid_fields(FRIDAY, SECOND_ARCHIVE_DAY);
    let (seen, result) = bench.trials(
        (&document, fields, Prefer::Seconds),
        &trials(&picks, &written),
        None,
    );
    assert!(matches!(result, Err(RunError::Invalid(_))), "{result:?}");
    assert!(seen.is_empty());
    assert!(files_in(written[0].path()).is_empty());
}

#[test]
fn a_hybrid_hold_past_the_window_is_purged_and_counted_across_both_sources() {
    let bench = HybridBench::new();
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
    let picks = [BTreeMap::from([(
        "lots".to_string(),
        ParamValue::Number("1".to_string()),
    )])];
    let written = folders(1);
    let fields = hybrid_fields(FRIDAY, FIRST_SECOND_DAY);
    let (_, result) = bench.trials(
        (&document, fields, Prefer::Seconds),
        &trials(&picks, &written),
        Some(1),
    );
    result.unwrap();
    let folder = written[0].path();
    let metrics = metrics_of(folder);
    assert_eq!(metrics["trades_dropped"], 2, "{metrics}");
    let dates: Vec<Date> = fills_of(folder).iter().map(|fill| fill.date).collect();
    assert_eq!(dates, [FRIDAY, FRIDAY]);
    let labels = metrics["labels"].to_string();
    assert!(labels.contains("Hybrid: 1 days per second"), "{labels}");
}
