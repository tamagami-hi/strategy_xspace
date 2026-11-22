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

fn delayed(model: FillModel, delay: Option<u32>) -> (Vec<Fill>, RunRecord, bool) {
    let day = date!(2026 - 10 - 26);
    let mut asked = fields(day, day);
    asked.fill_model = model;
    asked.fill_delay_seconds = delay;
    let (folder, summary) = Bench::examples().run(&example(), asked);
    let optimistic = summary
        .unwrap()
        .metrics
        .labels
        .contains(&OPTIMISTIC_FILLS.to_string());
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let record: RunRecord = read_json(&folder.path().join(RUN_FILE)).unwrap();
    (fills, record, optimistic)
}

#[test]
fn a_fill_delay_of_zero_or_one_gives_same_touch_s_and_next_touch_s_fills_exactly() {
    let (zero, record, optimistic) = delayed(FillModel::NextTouch, Some(0));
    let (same, plain, _) = delayed(FillModel::SameTouch, None);
    assert_eq!(zero, same);
    assert!(optimistic);
    assert_eq!(
        (record.fill_delay_seconds, plain.fill_delay_seconds),
        (Some(0), None)
    );
    let (one, record, optimistic) = delayed(FillModel::SameTouch, Some(1));
    let (next, plain, _) = delayed(FillModel::NextTouch, None);
    assert_eq!(one, next);
    assert!(!optimistic);
    assert_eq!(
        (record.fill_delay_seconds, plain.fill_delay_seconds),
        (Some(1), None)
    );
}

#[test]
fn a_fill_delay_of_two_or_five_fills_example_a_s_entries_at_the_next_second_captured_after_it() {
    let day = date!(2026 - 10 - 26);
    let decided = unix_second(day, time!(09:20:00)) as i64 * 1000;
    let filled = unix_second(day, time!(09:24:12)) as i64 * 1000;
    for (delay, late) in [(2, 250), (5, 247)] {
        let (fills, record, optimistic) = delayed(FillModel::NextTouch, Some(delay));
        let entries: Vec<_> = fills[..2]
            .iter()
            .map(|f| {
                (
                    f.decision_ts,
                    f.ts,
                    f.leg,
                    f.fill_price,
                    f.fill_delay_seconds,
                )
            })
            .collect();
        assert_eq!(
            entries,
            [
                (decided, filled, 0, 9_140, late),
                (decided, filled, 1, 10_570, late)
            ],
            "delay {delay}"
        );
        assert_eq!(record.fill_delay_seconds, Some(delay));
        assert!(!optimistic);
    }
}

#[test]
fn a_delay_on_an_ltp_run_is_refused_as_a_touch_model_s() {
    let day = date!(2026 - 10 - 26);
    let mut asked = fields(day, day);
    asked.fill_model = FillModel::Ltp;
    asked.fill_delay_seconds = Some(2);
    let (_, result) = Bench::examples().run(&example(), asked);
    assert!(
        matches!(&result, Err(RunError::Unsupported(message)) if message.contains("SIM-12")),
        "{result:?}"
    );
}
