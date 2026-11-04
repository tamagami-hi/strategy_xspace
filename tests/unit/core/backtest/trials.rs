use super::*;
use crate::backtest::support::{Bench, example, fields};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::trades::Trade;
use crate::spec::values::ParamValue;
use std::collections::BTreeMap;
use std::fs;
use std::mem::size_of;
use std::sync::atomic::AtomicBool;
use tempfile::tempdir;
use time::Date;
use time::macros::date;

const DAY: Date = date!(2026 - 10 - 26);

fn sl(pct: &str) -> ParamValues {
    BTreeMap::from([("sl_pct".to_string(), ParamValue::Number(pct.to_string()))])
}

#[test]
fn a_wave_runs_each_trial_exactly_as_a_run_of_its_own_on_any_number_of_threads() {
    let bench = Bench::examples();
    let document = example();
    let fields = fields(DAY, DAY);
    let picks = ["25", "15", "40"].map(sl);
    for threads in [1, 3] {
        let folders: Vec<_> = picks.iter().map(|_| tempdir().unwrap()).collect();
        let trials: Vec<Trial<'_>> = picks
            .iter()
            .zip(&folders)
            .map(|(values, folder)| Trial {
                values,
                folder: folder.path(),
            })
            .collect();
        let catalogue = bench.catalogue(&fields);
        let scratch = tempdir().unwrap();
        let input = bench.input(&document, fields, &catalogue, scratch.path());
        let mut seen = Vec::new();
        run_trials(
            &input,
            &Extras::default(),
            &trials,
            threads,
            &mut |_| {},
            &mut |index, summary| seen.push((index, summary.days_total)),
            &AtomicBool::new(false),
        )
        .unwrap();
        assert_eq!(seen, [(0, 1), (1, 1), (2, 1)]);
        for (values, folder) in picks.iter().zip(&folders) {
            let alone = trial_document(&document, values).unwrap();
            let (own, _) = bench.run(&alone, fields);
            assert_eq!(
                fs::read(own.path().join(FILLS_FILE)).unwrap(),
                fs::read(folder.path().join(FILLS_FILE)).unwrap(),
                "{values:?} on {threads} threads"
            );
        }
    }
}

#[test]
fn a_trial_writes_a_runs_files_and_its_base_view_but_no_equity_curve_or_events() {
    let bench = Bench::examples();
    let document = example();
    let fields = fields(DAY, DAY);
    let values = sl("25");
    let folder = tempdir().unwrap();
    let trials = [Trial {
        values: &values,
        folder: folder.path(),
    }];
    let catalogue = bench.catalogue(&fields);
    let scratch = tempdir().unwrap();
    let input = bench.input(&document, fields, &catalogue, scratch.path());
    run_trials(
        &input,
        &Extras::default(),
        &trials,
        1,
        &mut |_| {},
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .unwrap();
    let mut files: Vec<_> = fs::read_dir(folder.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    files.sort();
    assert_eq!(
        files,
        [
            "analysis",
            "daily.parquet",
            "fills.parquet",
            "metrics.json",
            "run.json",
            "trades.parquet"
        ]
    );
}

#[test]
fn a_value_that_does_not_fit_its_use_refuses_the_sweep_before_a_day_is_run() {
    let bench = Bench::examples();
    let document = example();
    let fields = fields(DAY, DAY);
    let values = BTreeMap::from([("sl_pct".to_string(), ParamValue::Text("x".to_string()))]);
    let folder = tempdir().unwrap();
    let trials = [Trial {
        values: &values,
        folder: folder.path(),
    }];
    let catalogue = bench.catalogue(&fields);
    let scratch = tempdir().unwrap();
    let input = bench.input(&document, fields, &catalogue, scratch.path());
    let result = run_trials(
        &input,
        &Extras::default(),
        &trials,
        1,
        &mut |_| {},
        &mut |_, _| {},
        &AtomicBool::new(false),
    );
    assert!(matches!(result, Err(RunError::Invalid(_))), "{result:?}");
    assert!(fs::read_dir(folder.path()).unwrap().next().is_none());
}

#[test]
fn a_stopped_sweep_says_so() {
    let bench = Bench::examples();
    let document = example();
    let fields = fields(DAY, DAY);
    let values = sl("25");
    let folder = tempdir().unwrap();
    let trials = [Trial {
        values: &values,
        folder: folder.path(),
    }];
    let catalogue = bench.catalogue(&fields);
    let scratch = tempdir().unwrap();
    let input = bench.input(&document, fields, &catalogue, scratch.path());
    let result = run_trials(
        &input,
        &Extras::default(),
        &trials,
        1,
        &mut |_| {},
        &mut |_, _| {},
        &AtomicBool::new(true),
    );
    assert!(matches!(result, Err(RunError::Stopped)), "{result:?}");
}

#[test]
fn a_wave_holds_what_fits_the_budget_and_never_less_than_one_trial() {
    let document = example();
    let per_day = (2 * (2 + 2) + 1) * STATE_ROW_BYTES;
    assert_eq!(
        wave_size(&document, 300, 5_000),
        WAVE_BUDGET_BYTES / (300 * per_day)
    );
    assert_eq!(wave_size(&document, 1, 3), 3);
    assert_eq!(wave_size(&document, usize::MAX, 3), 1);
    assert!(size_of::<Fill>() + size_of::<Trade>() < STATE_ROW_BYTES);
}
