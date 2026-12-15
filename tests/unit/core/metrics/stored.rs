use super::*;
use crate::archive::support::fixtures;
use crate::backtest::support::{Bench, example, fields, files_in};
use crate::metrics::counted::{is_counted, recounted};
use crate::metrics::report::METRICS_FILE;
use crate::results::positions::{POSITIONS_FILE, Position};
use serde_json::Value;
use time::macros::date;

const COUNTED_KEYS: [&str; 23] = [
    "trades",
    "legs",
    "trades_counted",
    "win_rate",
    "avg_win",
    "avg_loss",
    "payoff_ratio",
    "profit_factor",
    "expectancy_trade",
    "largest_win_trade",
    "largest_loss_trade",
    "sqn",
    "win_rate_ci",
    "mc_max_drawdown_p50",
    "mc_max_drawdown_p95",
    "mc_loss_streak_p95",
    "streak_win_trades",
    "streak_loss_trades",
    "runs_test_p",
    "edge_ratio",
    "avg_holding_seconds",
    "cost_per_trade",
    "net_pnl_per_lot",
];

const PERCENTAGE_BORNE: [&str; 8] = [
    "avg_loss",
    "expectancy_trade",
    "largest_loss_trade",
    "sqn",
    "mc_max_drawdown_p50",
    "mc_max_drawdown_p95",
    "cost_per_trade",
    "net_pnl_per_lot",
];

fn example_run() -> tempfile::TempDir {
    let bench = Bench::examples();
    let range = fields(date!(2026 - 10 - 26), date!(2026 - 10 - 28));
    let (folder, summary) = bench.run(&example(), range);
    summary.unwrap();
    folder
}

fn view_of(run: &Path) -> std::path::PathBuf {
    run.join("analysis/base/view")
}

#[test]
fn a_stored_view_reads_back_the_positions_its_run_wrote() {
    let folder = example_run();
    let run = folder.path();
    let found = stored_view(run, &view_of(run)).unwrap();
    let written: Vec<Position> = read_table(&view_of(run).join(POSITIONS_FILE)).unwrap();
    assert_eq!(found.positions.rows, written);
    assert_eq!(found.positions.legs, 5);
    assert_eq!(found.days.len(), 2);
}

fn metrics_of(run: &Path) -> serde_json::Map<String, Value> {
    let text = std::fs::read_to_string(run.join(METRICS_FILE)).unwrap();
    let mut kept: serde_json::Map<String, Value> = serde_json::from_str(&text).unwrap();
    kept.remove("ssp_schema");
    kept
}

fn kept_before_positions() -> tempfile::TempDir {
    let source = fixtures().join("examples/before-positions");
    let folder = tempfile::tempdir().unwrap();
    for name in files_in(&source) {
        let target = folder.path().join(&name);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::copy(source.join(&name), target).unwrap();
    }
    folder
}

#[test]
fn a_run_the_release_before_positions_kept_reads_by_position_as_a_run_made_now_writes() {
    let old = kept_before_positions();
    let run = old.path();
    assert!(!view_of(run).join(POSITIONS_FILE).exists());
    let kept = Value::Object(metrics_of(run));
    assert!(!is_counted(&kept));
    assert_eq!(kept["trades"]["value"], 5);
    let counted = counted_view(&stored_view(run, &view_of(run)).unwrap());
    let read = recounted(&kept, &counted).unwrap();
    let fresh = example_run();
    let written = metrics_of(fresh.path());
    for key in COUNTED_KEYS {
        if PERCENTAGE_BORNE.contains(&key) {
            assert_eq!(read[key]["n"], written[key]["n"], "{key}");
        } else {
            assert_eq!(read[key], written[key], "{key}");
        }
    }
    let cost = |metrics: &serde_json::Map<String, Value>| {
        metrics["cost_per_trade"]["value"].as_f64().unwrap()
    };
    let rounded_onto_ticks = f64::from((22_100 - 20_735) + (54_275 - 54_113) - 1) / 2.0;
    assert_eq!(
        cost(&written) - cost(read.as_object().unwrap()),
        rounded_onto_ticks
    );
    for (key, value) in kept.as_object().unwrap() {
        if !COUNTED_KEYS.contains(&key.as_str()) {
            assert_eq!(&read[key], value, "{key}");
        }
    }
    assert_eq!(read["trades"]["value"], 2);
    assert_eq!(read["legs"]["value"], 5);
}

fn with_document(run: &Path, edit: impl FnOnce(&mut Value)) {
    let path = run.join(RUN_FILE);
    let mut record: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    edit(&mut record["document"]);
    std::fs::write(&path, record.to_string()).unwrap();
}

#[test]
fn a_run_whose_document_a_later_rule_refuses_still_reads_its_positions() {
    let folder = example_run();
    let run = folder.path();
    let written = stored_view(run, &view_of(run)).unwrap();
    with_document(run, |document| {
        document["overall_risk"]["stop_loss"]["value_paise"] = Value::from(600_000);
    });
    let refused = std::fs::read_to_string(run.join(RUN_FILE)).unwrap();
    let refused: Value = serde_json::from_str(&refused).unwrap();
    let text = refused["document"].to_string();
    assert!(crate::spec::validate::validate(&text).document.is_none());
    assert_eq!(stored_view(run, &view_of(run)).unwrap(), written);
    assert_eq!(stored_books(run).unwrap(), Books::of(&example()));
}

#[test]
fn a_run_whose_document_cannot_be_read_says_so() {
    let folder = example_run();
    let run = folder.path();
    with_document(run, |document| document["legs"] = Value::from("none"));
    assert!(matches!(stored_books(run), Err(StoredError::Document)));
    assert!(matches!(
        stored_view(run, &view_of(run)),
        Err(StoredError::Document)
    ));
}
