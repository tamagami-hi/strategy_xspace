use super::stock_tests::{CANDLE_DAY, SECOND_DAY, StockBench, opening_at_0915, sources, walked};
use super::tests::fills_of;
use crate::backtest::Prefer;
use crate::backtest::WARM_UP_RESTARTED;
use crate::backtest::candle_trials::run_trials_hybrid;
use crate::backtest::input::RunSummary;
use crate::backtest::support::{files_in, read_only};
use crate::backtest::trials::{Trial, trial_document};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::table::read_table;
use crate::spec::values::{ParamValue, ParamValues};
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use tempfile::tempdir;
use time::Date;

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

fn lots(count: &str) -> ParamValues {
    BTreeMap::from([("lots".to_string(), ParamValue::Number(count.to_string()))])
}

#[test]
fn each_stock_hybrid_trial_writes_byte_for_byte_the_hybrid_run_of_its_own_values() {
    let bench = StockBench::both_days();
    let mut spec = opening_at_0915();
    spec["parameters"] = json!({
        "lots": { "value": 1, "sweep": { "from": 1, "to": 2, "step": 1 } }
    });
    spec["legs"][0]["lots"] = json!({ "param": "lots" });
    let document = read_only(&spec);
    let picks = ["1", "2"].map(lots);
    for prefer in Prefer::ALL {
        let written = [tempdir().unwrap(), tempdir().unwrap()];
        let trials: Vec<Trial<'_>> = picks
            .iter()
            .zip(&written)
            .map(|(values, folder)| Trial {
                values,
                folder: folder.path(),
            })
            .collect();
        let scratch = tempdir().unwrap();
        let mut seen = Vec::new();
        let walking = (&document, (CANDLE_DAY, SECOND_DAY), prefer, scratch.path());
        bench
            .walked(walking, |input, hybrid, extras| {
                let mut done = |index: usize, summary: &RunSummary| {
                    seen.push((index, summary.days_total));
                };
                let quiet = AtomicBool::new(false);
                let told = &mut done;
                run_trials_hybrid(
                    input,
                    hybrid,
                    extras,
                    &trials,
                    1,
                    (&mut |_| {}, told),
                    &quiet,
                )
            })
            .unwrap();
        assert_eq!(seen, [(0, 2), (1, 2)], "{prefer:?}");
        for (values, folder) in picks.iter().zip(&written) {
            let alone = trial_document(&document, values).unwrap();
            let (own, result) = bench.hybrid(&alone, (CANDLE_DAY, SECOND_DAY), prefer);
            result.unwrap();
            assert!(!fills_of(folder.path()).is_empty(), "{prefer:?}");
            assert_eq!(bytes_of(folder.path()), bytes_of(own.path()), "{prefer:?}");
        }
    }
}

#[test]
fn a_stock_s_remembering_expression_warms_up_again_on_its_first_per_second_day() {
    let bench = StockBench::both_days();
    let mut spec = opening_at_0915();
    spec["timing"]["entry"] = json!({ "between": ["09:15:00", "09:16:45"] });
    spec["entry"] = json!({ "type": "condition", "expr": "ema(spot, 3) > 0", "max_entries": 1 });
    let document = read_only(&spec);
    let (folder, result) = bench.hybrid(&document, (CANDLE_DAY, SECOND_DAY), Prefer::Minutes);
    result.unwrap();
    assert_eq!(sources(folder.path()), walked());
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    let restarted: Vec<Date> = events
        .iter()
        .filter(|event| event.kind == WARM_UP_RESTARTED)
        .map(|event| event.date)
        .collect();
    assert_eq!(restarted, [SECOND_DAY]);
}
