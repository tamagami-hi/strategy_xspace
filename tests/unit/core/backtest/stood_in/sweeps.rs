use super::support::*;
use crate::backtest::candle_trials::{Told, run_trials_hybrid, run_trials_on_candles};
use crate::backtest::hybrid::{HybridRun, Prefer, run_hybrid};
use crate::backtest::input::{Extras, FillModel, RunFields, RunInput};
use crate::backtest::ohlc_support::{
    FRIDAY, MONDAY, OhlcBench, candles, ohlc_fields, put_credit, run_week,
};
use crate::backtest::support::{Bench, example, fields, read_only};
use crate::backtest::trials::{Trial, run_trials};
use crate::candles::path::PathOrder;
use crate::spec::series::DataMode;
use crate::spec::values::ParamValues;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use tempfile::{TempDir, tempdir};
use time::Date;
use time::macros::date;

const DECEMBER: Date = date!(2026 - 12 - 01);
const OCTOBER: (Date, Date) = (date!(2026 - 10 - 26), date!(2026 - 10 - 30));
const BOTH: (Date, Date) = (MONDAY, OCTOBER.1);

fn seconds() -> Bench {
    let mut bench = Bench::examples();
    bench.charges = charges_from(&bench.charges, DECEMBER);
    bench.lot_sizes = lots_from(&bench.lot_sizes, "NIFTY", DECEMBER);
    bench
}

fn minutes() -> OhlcBench {
    let mut bench = OhlcBench::new();
    bench.charges = charges_from(&bench.charges, DECEMBER);
    bench.lot_sizes = lots_from(&bench.lot_sizes, "NIFTY", DECEMBER);
    bench
}

fn swept(sweep: impl FnOnce(&Path, &[Trial<'_>], Told<'_>)) -> ([TempDir; 2], Vec<Vec<String>>) {
    let folders = [tempdir().unwrap(), tempdir().unwrap()];
    let values = ParamValues::new();
    let trials = folders.each_ref().map(|folder| Trial {
        values: &values,
        folder: folder.path(),
    });
    let mut labels = vec![Vec::new(); 2];
    let scratch = tempdir().unwrap();
    let told: Told<'_> = (&mut |_| {}, &mut |at, summary| {
        labels[at].clone_from(&summary.metrics.labels);
    });
    sweep(scratch.path(), &trials, told);
    (folders, labels)
}

fn each_trial_names_its_own((folders, labels): ([TempDir; 2], Vec<Vec<String>>)) {
    for (folder, labels) in folders.iter().zip(&labels) {
        assert_eq!(stood(labels).len(), 2, "{labels:?}");
        let filled = fills(folder.path());
        assert!(!filled.is_empty());
        let charged = |fill: &crate::results::fills::Fill| fill.charges.total().is_some();
        assert!(
            filled
                .iter()
                .all(|fill| fill.lot_size == 65 && charged(fill))
        );
        let named = record(folder.path()).stand_ins.unwrap();
        assert_eq!((named.lot_sizes.len(), named.charges.len()), (1, 7));
    }
}

#[test]
fn every_trial_of_a_per_second_sweep_stands_in_and_says_so() {
    let (bench, document) = (seconds(), example());
    let fields = fields(OCTOBER.0, OCTOBER.1);
    let catalogue = bench.catalogue(&fields);
    each_trial_names_its_own(swept(|folder, trials, (progress, done)| {
        let input = bench.input(&document, fields, &catalogue, folder);
        let quiet = AtomicBool::new(false);
        let extras = Extras::default();
        run_trials(&input, &extras, trials, 1, progress, done, &quiet).unwrap();
    }));
}

#[test]
fn every_trial_of_a_candle_sweep_stands_in_and_says_so() {
    let (seconds, bench, root) = (seconds(), minutes(), run_week());
    let document = read_only(&put_credit());
    let fields = ohlc_fields(MONDAY, FRIDAY);
    let catalogue = bench.catalogue(&root, &fields);
    each_trial_names_its_own(swept(|folder, trials, told| {
        let input = RunInput {
            brokerage: None,
            ..seconds.input(&document, fields, &catalogue, folder)
        };
        let walked = candles(&root, PathOrder::Adverse);
        let quiet = AtomicBool::new(false);
        let extras = Extras::default();
        run_trials_on_candles(&input, &walked, &extras, trials, 1, told, &quiet).unwrap();
    }));
}

#[test]
fn a_hybrid_run_names_one_stand_in_over_the_days_of_both_its_sources() {
    let (seconds, bench, root) = (seconds(), minutes(), run_week());
    let mut document = put_credit();
    document["overall_risk"] = serde_json::Value::Null;
    let document = read_only(&document);
    let fields = RunFields {
        data_mode: DataMode::Hybrid,
        fill_model: FillModel::NextTouch,
        ..ohlc_fields(BOTH.0, BOTH.1)
    };
    let (own, on_candles) = (seconds.catalogue(&fields), bench.catalogue(&root, &fields));
    let folder = tempdir().unwrap();
    let input = seconds.input(&document, fields, &own, folder.path());
    let hybrid = HybridRun {
        candles: candles(&root, PathOrder::Adverse),
        candle_catalogue: &on_candles,
        prefer: Prefer::Seconds,
    };
    let quiet = AtomicBool::new(false);
    let ran = run_hybrid(&input, &hybrid, &Extras::default(), &mut |_| {}, &quiet).unwrap();
    let named = stood(&ran.metrics.labels);
    assert_eq!(named.len(), 2, "{named:?}");
    assert!(
        named[0].contains("used for contracts expiring 2026-07-28 to 2026-1"),
        "{named:?}"
    );
    assert!(
        named[1].contains("used for the days 2026-07-27 to 2026-10-"),
        "{named:?}"
    );
    let filled = fills(folder.path());
    let charged = filled.iter().filter(|fill| fill.charges.total().is_some());
    assert_eq!(charged.count(), filled.len());
    assert!(filled.iter().any(|fill| fill.date <= FRIDAY));
}

#[test]
fn every_trial_of_a_hybrid_sweep_stands_in_over_both_its_sources_and_says_so() {
    let (seconds, bench, root) = (seconds(), minutes(), run_week());
    let mut document = put_credit();
    document["overall_risk"] = serde_json::Value::Null;
    let document = read_only(&document);
    let fields = RunFields {
        data_mode: DataMode::Hybrid,
        fill_model: FillModel::NextTouch,
        ..ohlc_fields(BOTH.0, BOTH.1)
    };
    let (own, on_candles) = (seconds.catalogue(&fields), bench.catalogue(&root, &fields));
    let (folders, labels) = swept(|folder, trials, told| {
        let input = seconds.input(&document, fields, &own, folder);
        let hybrid = HybridRun {
            candles: candles(&root, PathOrder::Adverse),
            candle_catalogue: &on_candles,
            prefer: Prefer::Seconds,
        };
        let quiet = AtomicBool::new(false);
        let extras = Extras::default();
        run_trials_hybrid(&input, &hybrid, &extras, trials, 1, told, &quiet).unwrap();
    });
    for (folder, labels) in folders.iter().zip(&labels) {
        let named = stood(labels);
        assert_eq!(named.len(), 2, "{named:?}");
        assert!(named[0].contains("contracts expiring 2026-07-28 to 2026-1"));
        let filled = fills(folder.path());
        for days in [
            filled.iter().any(|fill| fill.date <= FRIDAY),
            filled.iter().any(|fill| fill.date >= OCTOBER.0),
        ] {
            assert!(days);
        }
        assert!(
            filled
                .iter()
                .all(|fill| fill.lot_size == 65 && fill.charges.total().is_some())
        );
    }
}
