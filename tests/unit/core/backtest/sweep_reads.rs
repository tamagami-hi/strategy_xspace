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
    assert_eq!(wave_size(&document, 7, 5), 5);
    assert_eq!(wave_size(&document, 10, 5), 3);
    let (bench, root) = archive_bench();
    let values: Vec<ParamValues> = [15, 20, 25, 30, 35].map(sl).to_vec();
    let folders: Vec<TempDir> = values.iter().map(|_| tempdir().unwrap()).collect();
    let swept = sweep((&bench, Some(&root)), &document, &values, &folders);
    assert_eq!(swept.running.iter().max(), Some(&5));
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
