use super::*;
use crate::backtest::support::{Bench, example, fields};
use crate::metrics::counted::{TRADES_COUNTED, is_counted, recounted};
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

#[test]
fn metrics_kept_by_legs_take_the_figures_a_new_run_writes_without_a_rerun() {
    let folder = example_run();
    let run = folder.path();
    let text = std::fs::read_to_string(run.join(METRICS_FILE)).unwrap();
    let mut written: Value = serde_json::from_str(&text).unwrap();
    written.as_object_mut().unwrap().remove("ssp_schema");
    let mut kept = written.clone();
    let object = kept.as_object_mut().unwrap();
    object.remove(TRADES_COUNTED);
    object.remove("legs");
    object.insert(
        "trades".to_string(),
        serde_json::json!({ "value": 5, "n": 5, "unit": "count" }),
    );
    assert!(!is_counted(&kept));
    let counted = counted_view(&stored_view(run, &view_of(run)).unwrap());
    let read = recounted(&kept, &counted).unwrap();
    for key in COUNTED_KEYS {
        assert_eq!(read[key], written[key], "{key}");
    }
    assert_eq!(read, written);
}

#[test]
fn a_run_whose_document_no_longer_validates_says_so() {
    let folder = example_run();
    let run = folder.path();
    let path = run.join(RUN_FILE);
    let mut record: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    record["document"]["legs"] = Value::Array(Vec::new());
    std::fs::write(&path, record.to_string()).unwrap();
    assert!(matches!(stored_books(run), Err(StoredError::Document)));
    assert!(matches!(
        stored_view(run, &view_of(run)),
        Err(StoredError::Document)
    ));
}
