use crate::backtest::input::{FillModel, RunError};
use crate::backtest::record::{RUN_FILE, RunRecord};
use crate::backtest::support::{Bench, example, fields};
use crate::clock::unix_second;
use crate::metrics::report::{METRICS_FILE, Metrics, OPTIMISTIC_FILLS};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::json::read_json;
use crate::results::table::read_table;
use time::macros::{date, time};

#[test]
fn same_touch_and_ltp_runs_fill_at_the_decision_second_and_are_labelled_optimistic() {
    let day = date!(2026 - 10 - 26);
    let bench = Bench::examples();
    let decided = unix_second(day, time!(09:20:00)) as i64 * 1000;
    let next = decided + 1000;
    for (model, at, ce, pe, optimistic) in [
        (FillModel::NextTouch, next, 10_140, 9_685, false),
        (FillModel::SameTouch, decided, 10_150, 9_700, true),
        (FillModel::Ltp, decided, 10_170, 9_710, true),
    ] {
        let mut asked = fields(day, day);
        asked.fill_model = model;
        let (folder, summary) = bench.run(&example(), asked);
        let summary = summary.unwrap();
        let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
        let entries: Vec<(i64, i64, i64)> = fills[..2]
            .iter()
            .map(|fill| (fill.decision_ts, fill.ts, fill.fill_price))
            .collect();
        assert_eq!(
            entries,
            [(decided, at, ce), (decided, at, pe)],
            "{}",
            model.name()
        );
        let label = OPTIMISTIC_FILLS.to_string();
        assert_eq!(summary.metrics.labels.contains(&label), optimistic);
        let written: Metrics = read_json(&folder.path().join(METRICS_FILE)).unwrap();
        assert_eq!(written.labels.contains(&label), optimistic);
        let record: RunRecord = read_json(&folder.path().join(RUN_FILE)).unwrap();
        assert_eq!(record.fill_model, model.name());
    }
}

#[test]
fn a_next_bar_open_run_is_refused_as_an_ohlc_runs_model() {
    let day = date!(2026 - 10 - 26);
    let mut asked = fields(day, day);
    asked.fill_model = FillModel::NextBarOpen;
    let (folder, result) = Bench::examples().run(&example(), asked);
    assert!(
        matches!(&result, Err(RunError::Unsupported(message)) if message.contains("next_bar_open") && message.contains("BAR-4")),
        "{result:?}"
    );
    assert_eq!(std::fs::read_dir(folder.path()).unwrap().count(), 0);
}
