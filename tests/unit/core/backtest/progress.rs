use crate::backtest::input::Progress;
use crate::backtest::run::run;
use crate::backtest::support::{Bench, example, fields, opening_second};
use crate::backtest::trials::{Trial, TrialProgress, run_trials};
use crate::backtest::{Extras, RunError};
use crate::spec::values::{ParamValue, ParamValues};
use std::collections::BTreeMap;
use std::sync::atomic::AtomicBool;
use tempfile::tempdir;
use time::macros::date;

fn sl(pct: &str) -> ParamValues {
    BTreeMap::from([("sl_pct".to_string(), ParamValue::Number(pct.to_string()))])
}

#[test]
fn a_runs_progress_ends_at_its_last_day() -> Result<(), RunError> {
    let bench = Bench::archive();
    let document = opening_second("NIFTY");
    let range = fields(date!(2026 - 08 - 27), date!(2026 - 09 - 01));
    let catalogue = bench.catalogue(&range);
    let folder = tempdir().unwrap();
    let input = bench.input(&document, range, &catalogue, folder.path());
    let mut seen: Vec<Progress> = Vec::new();
    run(
        &input,
        &mut |step| seen.push(*step),
        &AtomicBool::new(false),
    )?;
    let last = seen.last().map(|step| (step.days_done, step.days_total));
    assert_eq!(last, Some((3, 3)), "{seen:?}");
    Ok(())
}

#[test]
fn a_one_wave_sweep_names_its_running_trials_to_its_last_day_then_counts_them_done()
-> Result<(), RunError> {
    let bench = Bench::examples();
    let document = example();
    let range = fields(date!(2026 - 10 - 21), date!(2026 - 10 - 23));
    let picks = ["25", "15"].map(sl);
    let folders: Vec<_> = picks.iter().map(|_| tempdir().unwrap()).collect();
    let trials: Vec<Trial<'_>> = picks
        .iter()
        .zip(&folders)
        .map(|(values, folder)| Trial {
            values,
            folder: folder.path(),
        })
        .collect();
    let catalogue = bench.catalogue(&range);
    let scratch = tempdir().unwrap();
    let input = bench.input(&document, range, &catalogue, scratch.path());
    let mut seen: Vec<TrialProgress> = Vec::new();
    run_trials(
        &input,
        &Extras::default(),
        &trials,
        1,
        &mut |step| seen.push(*step),
        &mut |_, _| {},
        &AtomicBool::new(false),
    )?;
    let (last, during) = seen.split_last().unwrap();
    assert!(!during.is_empty());
    for step in during {
        assert_eq!(
            (step.trials_done, step.trials_running, step.trials_total),
            (0, 2, 2)
        );
    }
    let ended = during.last().map(|step| (step.days_done, step.days_total));
    assert_eq!(ended, Some((3, 3)), "{seen:?}");
    assert_eq!(
        (last.trials_done, last.trials_running, last.days_done),
        (2, 0, 3)
    );
    Ok(())
}
