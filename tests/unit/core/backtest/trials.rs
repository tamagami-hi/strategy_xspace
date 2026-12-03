use super::*;
use crate::backtest::conditions::condition;
use crate::backtest::support::{Bench, example, fields};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::table::read_table;
use crate::results::trades::Trade;
use crate::spec::values::ParamValue;
use crate::tables::RiskFreeRateRow;
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::mem::size_of;
use std::sync::atomic::AtomicBool;
use tempfile::tempdir;
use time::Date;
use time::macros::date;

const DAY: Date = date!(2026 - 10 - 26);
const WINDOW: [&str; 2] = ["09:20:00", "14:20:00"];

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
fn a_trial_keeps_no_curve_yet_reads_the_intraday_drawdown_its_own_run_reads() {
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
    let mut found = None;
    run_trials(
        &input,
        &Extras::default(),
        &trials,
        1,
        &mut |_| {},
        &mut |_, summary| found = Some(summary.metrics.intraday_max_drawdown.clone()),
        &AtomicBool::new(false),
    )
    .unwrap();
    let alone = trial_document(&document, &values).unwrap();
    let (_, own) = bench.run(&alone, fields);
    let own = own.unwrap().metrics.intraday_max_drawdown;
    assert!(own.value.is_some(), "{own:?}");
    assert_eq!(found, Some(own));
}

#[test]
fn a_trial_writes_a_runs_files_its_path_and_its_base_view_but_no_equity_curve_or_events() {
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
            "path.parquet",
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

#[test]
fn a_trial_s_enum_value_reaches_the_run() {
    let mut json = crate::spec::support::example_a();
    json["legs"][0]["action"] = serde_json::json!({ "param": "side" });
    json["parameters"]["side"] = serde_json::json!({ "value": "sell", "sweep": null });
    let given = crate::backtest::support::read_only(&json);
    let values = BTreeMap::from([("side".to_string(), ParamValue::Text("buy".to_string()))]);
    let trial = trial_document(&given, &values).unwrap();
    let bench = Bench::examples();
    let day = date!(2026 - 10 - 26);
    let (folder, summary) = bench.run(&trial, fields(day, day));
    summary.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let first = fills.iter().find(|fill| fill.leg == 0).unwrap();
    assert_eq!(first.side, crate::results::fills::Side::Buy);
}

fn iv_rise(value: &str) -> ParamValues {
    BTreeMap::from([("rise".to_string(), ParamValue::Number(value.to_string()))])
}

#[test]
fn a_wave_that_reads_atm_iv_runs_each_trial_exactly_as_its_own_run() {
    let bench = Bench::examples();
    let rates = [RiskFreeRateRow {
        id: 1,
        effective_from: date!(2026 - 06 - 06),
        rate_ppb: 55_000_000,
    }];
    let extras = Extras {
        risk_free_rates: &rates,
        ..Extras::default()
    };
    let entry = "atm_iv > param(\"rise\") * ago(atm_iv, 1m)";
    let document = condition(WINDOW, entry, 3, &["atm_iv < ago(atm_iv, 1m)"], |doc| {
        doc["parameters"] = json!({ "rise": { "value": 1, "sweep": null } });
    });
    let fields = fields(date!(2026 - 10 - 19), date!(2026 - 10 - 28));
    let picks = ["1", "1.001", "1.003"].map(iv_rise);
    for threads in [1, 2] {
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
        let stop = AtomicBool::new(false);
        run_trials(
            &input,
            &extras,
            &trials,
            threads,
            &mut |_| {},
            &mut |_, _| {},
            &stop,
        )
        .unwrap();
        for (values, folder) in picks.iter().zip(&folders) {
            let alone = trial_document(&document, values).unwrap();
            let (own, _) = bench.run_with(&alone, fields, &extras);
            let fills = fs::read(own.path().join(FILLS_FILE)).unwrap();
            assert!(
                !read_table::<Fill>(&own.path().join(FILLS_FILE))
                    .unwrap()
                    .is_empty()
            );
            assert_eq!(
                fs::read(folder.path().join(FILLS_FILE)).unwrap(),
                fills,
                "{values:?} on {threads} threads"
            );
        }
    }
}
