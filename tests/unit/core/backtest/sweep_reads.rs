use super::*;
use crate::archive::source::opens::take;
use crate::archive::support::fixtures;
use crate::backtest::determinism::files_under;
use crate::backtest::support::{Bench, edited, example, fields};
use crate::candles::support::copied;
use crate::spec::values::ParamValue;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use tempfile::{TempDir, tempdir};
use time::Date;
use time::macros::date;

const FROM: Date = date!(2026 - 10 - 19);
const TO: Date = date!(2026 - 10 - 28);

fn sl(pct: u32) -> ParamValues {
    BTreeMap::from([("sl_pct".to_string(), ParamValue::Number(pct.to_string()))])
}

fn reentering() -> Document {
    edited(|json| {
        let legs = json["legs"].as_array().unwrap().clone();
        let mut four = Vec::new();
        for prefix in ["a", "b"] {
            for leg in &legs {
                let mut leg = leg.clone();
                leg["id"] = Value::from(format!("{prefix}_{}", leg["id"].as_str().unwrap()));
                leg["reentry"] = json!({ "on": "stop_loss", "type": "re_cost", "max_count": 20 });
                four.push(leg);
            }
        }
        json["legs"] = Value::from(four);
        json["overall_reentry"] = json!({ "on": "stop_loss", "type": "re_asap", "max_count": 10 });
    })
}

fn archive_bench() -> (Bench, PathBuf) {
    let held: TempDir = copied(&fixtures().join("examples"));
    let root = held.path().to_path_buf();
    (Bench::written(held), root)
}

struct Swept {
    running: Vec<usize>,
}

fn sweep(
    (bench, counted): (&Bench, Option<&Path>),
    document: &Document,
    values: &[ParamValues],
    folders: &[TempDir],
) -> Swept {
    let fields = fields(FROM, TO);
    let trials: Vec<Trial<'_>> = values
        .iter()
        .zip(folders)
        .map(|(values, folder)| Trial {
            values,
            folder: folder.path(),
        })
        .collect();
    let catalogue = bench.catalogue(&fields);
    let scratch = tempdir().unwrap();
    let input = bench.input(document, fields, &catalogue, scratch.path());
    if let Some(root) = counted {
        take(root);
    }
    let mut running = Vec::new();
    run_trials(
        &input,
        &Extras::default(),
        &trials,
        2,
        &mut |step| running.push(step.trials_running),
        &mut |_, _| {},
        &AtomicBool::new(false),
    )
    .unwrap();
    Swept { running }
}

fn nifty_decodes(root: &Path) -> Vec<u32> {
    take(root)
        .into_iter()
        .filter(|(path, _)| path.starts_with("INDICES/NIFTY"))
        .map(|(_, count)| count.decodes())
        .collect()
}

#[test]
fn a_sweep_sizes_its_waves_by_the_ranges_trading_days() {
    let document = reentering();
    assert_eq!(pass_size(5), 5);
    let (bench, root) = archive_bench();
    let values: Vec<ParamValues> = [15, 20, 25, 30, 35].map(sl).to_vec();
    let folders: Vec<TempDir> = values.iter().map(|_| tempdir().unwrap()).collect();
    let swept = sweep((&bench, Some(&root)), &document, &values, &folders);
    assert_eq!(swept.running.iter().max(), Some(&5));
    assert_eq!(nifty_decodes(&root), [1; 7]);
}

#[test]
fn a_sweep_of_many_trials_decodes_each_day_file_once() {
    let document = reentering();
    let (bench, root) = archive_bench();
    let values: Vec<ParamValues> = (0..12).map(|step| sl(15 + step)).collect();
    let folders: Vec<TempDir> = values.iter().map(|_| tempdir().unwrap()).collect();
    let swept = sweep((&bench, Some(&root)), &document, &values, &folders);
    assert_eq!(swept.running.iter().max(), Some(&12));
    assert_eq!(nifty_decodes(&root), [1; 7]);
}

#[test]
fn a_trial_writes_every_file_its_own_run_writes_with_the_same_bytes() {
    let bench = Bench::examples();
    let document = example();
    let values: Vec<ParamValues> = [15, 25, 40].map(sl).to_vec();
    let folders: Vec<TempDir> = values.iter().map(|_| tempdir().unwrap()).collect();
    sweep((&bench, None), &document, &values, &folders);
    for (values, folder) in values.iter().zip(&folders) {
        let mut trial = BTreeMap::new();
        files_under(folder.path(), folder.path(), &mut trial);
        let alone = trial_document(&document, values).unwrap();
        let (own, summary) = bench.run(&alone, fields(FROM, TO));
        summary.unwrap();
        let mut run = BTreeMap::new();
        files_under(own.path(), own.path(), &mut run);
        assert!(trial.len() > 5, "{:?}", trial.keys());
        for (path, bytes) in &trial {
            assert_eq!(run.get(path), Some(bytes), "{values:?} {}", path.display());
        }
    }
}

fn depth(n: &str) -> ParamValues {
    BTreeMap::from([("n".to_string(), ParamValue::Number(n.to_string()))])
}

#[test]
fn a_wave_with_one_warming_trial_writes_what_each_own_run_writes() {
    let level = "sma(bar(spot, \"1d\").close, param(\"n\")) > 0 and spot > 0";
    let document =
        crate::backtest::conditions::condition(["09:15:00", "14:20:00"], level, 1, &[], |doc| {
            doc["parameters"] = json!({ "n": { "value": 1 } });
        });
    let bench = Bench::examples();
    let range = fields(date!(2026 - 10 - 23), date!(2026 - 10 - 23));
    let values = [depth("1"), depth("5")];
    let folders: Vec<TempDir> = values.iter().map(|_| tempdir().unwrap()).collect();
    let trials: Vec<Trial<'_>> = values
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
    let stop = AtomicBool::new(false);
    run_trials(
        &input,
        &Extras::default(),
        &trials,
        2,
        &mut |_| {},
        &mut |_, _| {},
        &stop,
    )
    .unwrap();
    for (values, folder) in values.iter().zip(&folders) {
        let alone = trial_document(&document, values).unwrap();
        let (own, summary) = bench.run(&alone, range);
        summary.unwrap();
        let (mut trial, mut run) = (BTreeMap::new(), BTreeMap::new());
        files_under(folder.path(), folder.path(), &mut trial);
        files_under(own.path(), own.path(), &mut run);
        for (path, bytes) in &trial {
            assert_eq!(run.get(path), Some(bytes), "{values:?} {}", path.display());
        }
    }
    let filled = |folder: &TempDir| std::fs::read(folder.path().join("fills.parquet")).unwrap();
    assert_ne!(filled(&folders[0]), filled(&folders[1]));
}

#[test]
fn a_trial_keeps_no_rows_only_a_run_writes() {
    use crate::backtest::days::{Keep, Simulated, Wave, simulate_wave};
    use crate::backtest::record::TRIAL_EVENT_KINDS;
    let bench = Bench::examples();
    let document = example();
    let range = fields(date!(2026 - 10 - 26), date!(2026 - 10 - 26));
    let catalogue = bench.catalogue(&range);
    let scratch = tempdir().unwrap();
    let input = bench.input(&document, range, &catalogue, scratch.path());
    let kept = |keep: Keep| -> Simulated {
        let wave = Wave {
            documents: std::slice::from_ref(&document),
            in_run: None,
            risk_free_rates: &[],
            market_rows: &[],
            minute_rows: &[],
            threads: 1,
            keep,
            entries_end: &[],
            ticks: None,
            prepared: None,
            daily: None,
        };
        let stop = AtomicBool::new(false);
        simulate_wave(&input, &wave, &mut |_| {}, &stop)
            .unwrap()
            .swap_remove(0)
    };
    let run = kept(Keep::RUN);
    assert!(!run.entry_ivs.is_empty());
    let other = |simulated: &Simulated| {
        let kinds = simulated.events.iter().map(|event| event.kind.as_str());
        kinds
            .filter(|kind| !TRIAL_EVENT_KINDS.contains(kind))
            .count()
    };
    assert!(other(&run) > 0, "{:?}", run.events);
    let trial = kept(Keep::TRIAL);
    assert_eq!(
        (trial.entry_ivs.len(), trial.brokerage_orders.len()),
        (0, 0)
    );
    assert_eq!(other(&trial), 0);
    assert_eq!((trial.fills, trial.trades), (run.fills, run.trades));
}

#[test]
fn a_trials_run_record_names_the_crosses_its_run_names() {
    use crate::backtest::days::{Keep, Simulated, Wave, simulate_wave};
    use crate::backtest::record::crosses_after_gaps;
    use crate::spec::cross_events::CROSS_FIRED;
    let crossing = "spot crosses_above last_when(spot < 24970, spot, 30m)";
    let document = crate::backtest::leg_risk::bare(|doc| {
        doc["exit_conditions"] = json!([{ "expr": crossing, "exit": "all" }]);
    });
    let bench = Bench::examples();
    let range = fields(FROM, TO);
    let catalogue = bench.catalogue(&range);
    let scratch = tempdir().unwrap();
    let input = bench.input(&document, range, &catalogue, scratch.path());
    let kept = |keep: Keep| -> Simulated {
        let wave = Wave {
            documents: std::slice::from_ref(&document),
            in_run: None,
            risk_free_rates: &[],
            market_rows: &[],
            minute_rows: &[],
            threads: 1,
            keep,
            entries_end: &[],
            ticks: None,
            prepared: None,
            daily: None,
        };
        let stop = AtomicBool::new(false);
        simulate_wave(&input, &wave, &mut |_| {}, &stop)
            .unwrap()
            .swap_remove(0)
    };
    let fired = |simulated: &Simulated| {
        let crosses = simulated
            .events
            .iter()
            .filter(|event| event.kind == CROSS_FIRED);
        crosses.cloned().collect::<Vec<_>>()
    };
    let (run, trial) = (kept(Keep::RUN), kept(Keep::TRIAL));
    assert!(!fired(&run).is_empty());
    assert_eq!(fired(&trial), fired(&run));
    assert_eq!(
        crosses_after_gaps(&trial.events),
        crosses_after_gaps(&run.events)
    );
}
