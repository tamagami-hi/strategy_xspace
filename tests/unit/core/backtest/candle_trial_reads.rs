use super::run_trials_on_candles;
use crate::archive::source::opens::{Count, take};
use crate::backtest::candle_run::refused;
use crate::backtest::candle_sources::grouped;
use crate::backtest::candle_walk::walk_groups;
use crate::backtest::input::{AdminRows, Extras, RunInput};
use crate::backtest::ohlc_support::{
    OhlcBench, THURSDAY, WEDNESDAY, candles, entering_on, ohlc_fields, put_credit, run_week,
};
use crate::backtest::support::{files_in, read_only, strategy};
use crate::backtest::trials::Trial;
use crate::candles::path::PathOrder;
use crate::candles::support::copied;
use crate::spec::document::Document;
use crate::spec::values::{ParamValue, ParamValues};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use tempfile::{TempDir, tempdir};

fn bytes_of(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files = files_in(folder);
    files.sort();
    files
        .into_iter()
        .map(|file| {
            let bytes = fs::read(folder.join(&file)).unwrap();
            (file, bytes)
        })
        .collect()
}

fn decodes(read: &BTreeMap<PathBuf, Count>, folder: &str) -> Vec<u32> {
    read.iter()
        .filter(|(path, _)| path.starts_with(folder))
        .map(|(_, count)| count.decodes())
        .collect()
}

fn input_on<'a>(
    bench: &'a OhlcBench,
    document: &'a Document,
    (catalogue, scratch): (&'a crate::catalogue::object::Catalogue, &'a Path),
) -> RunInput<'a> {
    RunInput {
        document,
        strategy: strategy(),
        fields: ohlc_fields(WEDNESDAY, THURSDAY),
        brokerage: None,
        archive: &bench.archive,
        tables: AdminRows {
            sessions: &bench.sessions,
            lot_sizes: &bench.lot_sizes,
            charges: &bench.charges,
            holidays: &bench.holidays,
            ticks: &[],
        },
        catalogue,
        folder: scratch,
        store: None,
    }
}

struct Swept {
    folders: Vec<TempDir>,
    read: BTreeMap<PathBuf, Count>,
}

fn sweep(
    document: &Document,
    picks: &[ParamValues],
    (embargo, threads): (Option<usize>, usize),
) -> Swept {
    let held = copied(&run_week());
    let root = held.path();
    let bench = OhlcBench::new();
    let catalogue = bench.catalogue(root, &ohlc_fields(WEDNESDAY, THURSDAY));
    let scratch = tempdir().unwrap();
    let folders: Vec<TempDir> = picks.iter().map(|_| tempdir().unwrap()).collect();
    let trials: Vec<Trial<'_>> = picks
        .iter()
        .zip(&folders)
        .map(|(values, folder)| Trial {
            values,
            folder: folder.path(),
        })
        .collect();
    let input = input_on(&bench, document, (&catalogue, scratch.path()));
    let extras = Extras {
        risk_free_rates: &bench.rates,
        embargo,
        ..Extras::default()
    };
    take(root);
    run_trials_on_candles(
        &input,
        &candles(root, PathOrder::Adverse),
        &extras,
        &trials,
        threads,
        (&mut |_| {}, &mut |_, _| {}),
        &AtomicBool::new(false),
    )
    .unwrap();
    Swept {
        folders,
        read: take(root),
    }
}

fn own(documents: &[Document], threads: usize) -> Swept {
    let held = copied(&run_week());
    let root = held.path();
    let bench = OhlcBench::new();
    let fields = ohlc_fields(WEDNESDAY, THURSDAY);
    let catalogue = bench.catalogue(root, &fields);
    let scratch = tempdir().unwrap();
    let on = candles(root, PathOrder::Adverse);
    let checked: Vec<Document> = documents
        .iter()
        .map(|document| {
            let input = input_on(&bench, document, (&catalogue, scratch.path()));
            refused(&input, &on, Extras::default().accepted).unwrap()
        })
        .collect();
    let folders: Vec<TempDir> = documents.iter().map(|_| tempdir().unwrap()).collect();
    let none = ParamValues::new();
    let trials: Vec<Trial<'_>> = folders
        .iter()
        .map(|folder| Trial {
            values: &none,
            folder: folder.path(),
        })
        .collect();
    let input = input_on(&bench, &documents[0], (&catalogue, scratch.path()));
    let extras = Extras {
        risk_free_rates: &bench.rates,
        ..Extras::default()
    };
    take(root);
    walk_groups(
        &input,
        &on,
        &extras,
        (&checked, &trials),
        threads,
        (&mut |_| {}, &mut |_, _| {}),
        &AtomicBool::new(false),
    )
    .unwrap();
    Swept {
        folders,
        read: take(root),
    }
}

fn alone(document: &Document) -> Vec<(String, Vec<u8>)> {
    let bench = OhlcBench::new();
    let root = run_week();
    let fields = ohlc_fields(WEDNESDAY, THURSDAY);
    let (folder, result) = bench.run(document, fields, &candles(&root, PathOrder::Adverse));
    result.unwrap();
    bytes_of(folder.path())
}

fn swept() -> Document {
    let mut spec = put_credit();
    spec["parameters"] = json!({
        "sl_pct": { "value": 30, "sweep": { "from": 10, "to": 30, "step": 10 } }
    });
    spec["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": { "param": "sl_pct" } });
    read_only(&spec)
}

fn picked(name: &str, values: &[&str]) -> Vec<ParamValues> {
    values
        .iter()
        .map(|value| {
            let value = ParamValue::Number((*value).to_string());
            BTreeMap::from([(name.to_string(), value)])
        })
        .collect()
}

#[test]
fn a_candle_sweep_decodes_each_chain_file_once_a_wave() {
    let picks = picked("sl_pct", &["10", "20", "30"]);
    for threads in [1, 3] {
        let swept = sweep(&swept(), &picks, (None, threads));
        let chain = decodes(&swept.read, "1MIN/CHAIN");
        assert!(!chain.is_empty());
        assert!(
            chain.iter().all(|decodes| *decodes == 2),
            "{threads}: {chain:?}"
        );
    }
}

#[test]
fn an_embargo_pass_rewalks_each_day_once_for_the_trials_it_shortens() {
    let mut spec = put_credit();
    spec["strategy_type"] = json!({ "type": "btst", "exit_next_day_at": "09:16:00" });
    spec["timing"]["exit_time"] = Value::Null;
    spec["timing"]["no_reentry_after"] = Value::Null;
    spec["overall_risk"] = Value::Null;
    spec["parameters"] = json!({
        "lots": { "value": 1, "sweep": { "from": 1, "to": 2, "step": 1 } }
    });
    spec["legs"][0]["lots"] = json!({ "param": "lots" });
    let swept = sweep(
        &read_only(&spec),
        &picked("lots", &["1", "2"]),
        (Some(1), 1),
    );
    let chain = decodes(&swept.read, "1MIN/CHAIN");
    assert!(!chain.is_empty());
    assert!(chain.iter().all(|decodes| *decodes == 3), "{chain:?}");
}

fn ranged() -> Document {
    let mut spec = entering_on(
        r#"time >= 09:30:00 and spot > 0 and bar(spot, "1d").high - bar(spot, "1d").low > param("range")"#,
    );
    spec["parameters"] = json!({
        "range": { "value": 300, "sweep": { "values": [300, 400] } }
    });
    read_only(&spec)
}

#[test]
fn a_daily_bar_sweep_reads_each_spot_session_once() {
    let swept = sweep(&ranged(), &picked("range", &["300", "400"]), (None, 2));
    let spot = decodes(&swept.read, "1MIN/INDEX");
    assert!(!spot.is_empty());
    assert!(spot.iter().all(|decodes| *decodes == 1), "{spot:?}");
}

#[test]
fn trials_on_different_sources_walk_apart_and_write_their_own_runs() {
    let quiet = read_only(&entering_on("time >= 09:30:00 and spot > 0"));
    let traded = read_only(&entering_on(
        r#"time >= 09:30:00 and bar(option("strike:25000", "CE"), "1m").volume >= 0"#,
    ));
    let documents = [quiet, traded];
    let groups = grouped(
        &candles(&run_week(), PathOrder::Adverse),
        &documents,
        ohlc_fields(WEDNESDAY, THURSDAY).bar_timeframe,
        &OhlcBench::new().sessions,
    )
    .unwrap();
    assert_eq!(groups.len(), 2);
    let walked = own(&documents, 2);
    for (document, folder) in documents.iter().zip(&walked.folders) {
        assert_eq!(bytes_of(folder.path()), alone(document));
    }
    let chain = decodes(&walked.read, "1MIN/CHAIN");
    assert!(!chain.is_empty());
    assert!(chain.iter().all(|decodes| *decodes == 4), "{chain:?}");
}

#[test]
fn trials_of_two_lookbacks_share_one_read_and_label_as_their_own_runs() {
    let near = read_only(&entering_on(
        r#"time >= 09:30:00 and bar(spot, "1d").close > 0"#,
    ));
    let far = read_only(&entering_on(
        r#"time >= 09:30:00 and stdev(ln(bar(spot, "1d").close / bar(spot, "1d").close[1]), 3) >= 0"#,
    ));
    let documents = [near, far];
    let walked = own(&documents, 1);
    for (document, folder) in documents.iter().zip(&walked.folders) {
        assert_eq!(bytes_of(folder.path()), alone(document));
    }
    let spot = decodes(&walked.read, "1MIN/INDEX");
    assert!(!spot.is_empty());
    assert!(spot.iter().all(|decodes| *decodes == 1), "{spot:?}");
}
