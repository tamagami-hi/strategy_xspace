use crate::adjust::support::{SECOND_0, daily, numbered, run};
use crate::adjust::view::{Run, Stored, adjust};
use crate::backtest::input::RunFields;
use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::backtest::support::{Bench, fields, files_in, opening_second};
use crate::metrics::report::{METRICS_FILE, Metrics};
use crate::metrics::value::{Needs, Value as Figure};
use crate::results::fills::Fill;
use crate::results::json::{read_json, write_json};
use crate::results::settings::Settings;
use crate::results::trades::Trade;
use serde_json::{Map, Value, json};
use std::path::Path;
use time::macros::date;

const DAY: u64 = 86_400;
const VIEW_METRICS: &str = "analysis/base/view/metrics.json";
const KEPT_RUN: &str = include_str!("../../../fixtures/examples/metrics/kept-run.json");

fn object(folder: &Path, name: &str) -> Map<String, Value> {
    serde_json::from_slice(&std::fs::read(folder.join(name)).unwrap()).unwrap()
}

fn asked(benchmark_sharpe: Option<f64>) -> RunFields {
    RunFields {
        capital_paise: Some(50_000_000),
        benchmark_sharpe,
        ..fields(date!(2026 - 08 - 27), date!(2026 - 10 - 29))
    }
}

#[test]
fn a_benchmark_changes_one_key_of_metrics_json_one_of_run_json_and_no_other_file() {
    let bench = Bench::archive();
    let document = opening_second("NIFTY");
    let (plain, _) = bench.run(&document, asked(None));
    let (set, _) = bench.run(&document, asked(Some(1.5)));
    let names = files_in(set.path());
    assert_eq!(names, files_in(plain.path()));
    let others = names
        .iter()
        .filter(|name| ![METRICS_FILE, RUN_FILE, VIEW_METRICS].contains(&name.as_str()));
    for name in others {
        let bytes = |folder: &Path| std::fs::read(folder.join(name)).unwrap();
        assert_eq!(bytes(plain.path()), bytes(set.path()), "{name}");
    }
    let mut metrics = object(set.path(), METRICS_FILE);
    let mut unset = object(plain.path(), METRICS_FILE);
    let (found, needing) = (
        metrics.remove("psr_benchmark").unwrap(),
        unset.remove("psr_benchmark").unwrap(),
    );
    assert_eq!(found.get("needs"), None);
    assert_eq!(needing["needs"], "benchmark");
    assert_eq!(metrics, unset);
    assert_eq!(
        object(set.path(), VIEW_METRICS),
        object(set.path(), METRICS_FILE)
    );
    let mut record = object(set.path(), RUN_FILE);
    assert_eq!(record.remove("benchmark_sharpe"), Some(json!(1.5)));
    assert_eq!(record, object(plain.path(), RUN_FILE));
}

#[test]
fn run_json_keeps_the_benchmark_and_a_run_with_none_has_no_key() {
    let bench = Bench::archive();
    let document = opening_second("NIFTY");
    let (plain, _) = bench.run(&document, asked(None));
    let (set, _) = bench.run(&document, asked(Some(-0.25)));
    let read = |folder: &Path| -> RunRecord { read_json(&folder.join(RUN_FILE)).unwrap() };
    assert_eq!(read(set.path()).benchmark_sharpe, Some(-0.25));
    assert_eq!(read(plain.path()).benchmark_sharpe, None);
    assert!(!object(plain.path(), RUN_FILE).contains_key("benchmark_sharpe"));
}

#[test]
fn a_kept_run_json_reads_with_no_benchmark_and_writes_back_byte_for_byte() {
    let folder = tempfile::tempdir().unwrap();
    let path = folder.path().join(RUN_FILE);
    std::fs::write(&path, KEPT_RUN).unwrap();
    let read: RunRecord = read_json(&path).unwrap();
    assert_eq!(read.benchmark_sharpe, None);
    write_json(&path, &read).unwrap();
    assert_eq!(std::fs::read_to_string(&path).unwrap(), KEPT_RUN);
}

#[test]
fn a_view_works_the_run_s_benchmark_on_its_own_days_and_changes_nothing_else() {
    let made: Vec<_> = [12_710, 9_010, 11_300, 8_700, 12_100]
        .into_iter()
        .enumerate()
        .map(|(place, exit)| {
            let date = date!(2026 - 10 - 26) + time::Duration::days(place as i64);
            let first = 1 + 10 * place as u32;
            let open = SECOND_0 + DAY * place as u64;
            (date, numbered(date, open, exit, first, first))
        })
        .collect();
    let days: Vec<_> = made
        .iter()
        .map(|(date, day)| daily(*date, day, Some(5), Some(1_500), Some(1_525)))
        .collect();
    let fills: Vec<Fill> = made.iter().flat_map(|(_, day)| day.fills.clone()).collect();
    let trades: Vec<Trade> = made
        .iter()
        .flat_map(|(_, day)| day.trades.clone())
        .collect();
    let stored = Stored {
        fills: &fills,
        trades: &trades,
        days: &days,
        path: &[],
    };
    let settings = Settings {
        excluded_dates: Some(vec![date!(2026 - 10 - 30)]),
        ..Settings::default()
    };
    let plain = adjust(&stored, &settings, &run(true));
    assert_eq!(plain.metrics.psr_benchmark.needs, Some(Needs::Benchmark));
    let Some(Figure::Real(own)) = plain.metrics.sharpe.value else {
        panic!("{:?}", plain.metrics.sharpe);
    };
    let benched = Run {
        benchmark_sharpe: Some(own),
        ..run(true)
    };
    let view = adjust(&stored, &settings, &benched);
    let Some(Figure::Real(found)) = view.metrics.psr_benchmark.value else {
        panic!("{:?}", view.metrics.psr_benchmark);
    };
    assert!((found - 0.5).abs() < 1e-12, "{found}");
    assert_eq!(view.record, plain.record);
    let without = Metrics {
        psr_benchmark: plain.metrics.psr_benchmark.clone(),
        ..view.metrics
    };
    assert_eq!(without, plain.metrics);
}
