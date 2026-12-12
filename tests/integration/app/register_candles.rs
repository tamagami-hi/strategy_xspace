use crate::process::run_to_exit;
use crate::register::fixtures;
use crate::register_matrix::three_roots;
use serde_json::{Value, json};
use ssp_app::jobs::{market as job_market, registry};
use ssp_core::registry::log::read_log;
use std::fs;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use time::macros::date;

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");
const CANDLE_KEYS: u64 = 1 + 202 + 1;

fn ohlc() -> String {
    fixtures().join("candles/OHLC").display().to_string()
}

fn register_with(archive: &Path, registry: &Path, candles: Option<&str>) -> (Option<i32>, Value) {
    let (archive, registry) = (
        archive.display().to_string(),
        registry.display().to_string(),
    );
    let mut args = vec![
        "check",
        "register",
        "--archive",
        &archive,
        "--registry",
        &registry,
    ];
    args.extend(
        candles
            .map(|root| ["--candles", root])
            .into_iter()
            .flatten(),
    );
    let output = run_to_exit(BINARY, &args, &[]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let report = serde_json::from_slice(&output.stdout).unwrap_or_else(|_| panic!("{stderr}"));
    (output.status.code(), report)
}

#[test]
fn check_register_registers_the_candle_files_after_the_archive_and_the_rebuild_reproduces_both() {
    let archive = three_roots();
    let registry = tempfile::tempdir().unwrap();
    let (code, report) = register_with(archive.path(), registry.path(), Some(&ohlc()));
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(
        report["registered"],
        json!({"dates": 4, "source_days": 8, "new_keys": 281})
    );
    let nifty100 = json!({
        "source": "OHLC/1MIN/INDEX/NSE/NIFTY100",
        "reason": "the classifier has no index row for NIFTY100",
        "days": 1,
        "first_date": "2024-03-28",
        "last_date": "2024-03-28",
    });
    assert_eq!(
        report["candles"],
        json!({
            "root": ohlc(),
            "root_found": true,
            "dates": 5,
            "source_days": 13,
            "new_keys": CANDLE_KEYS,
            "already_registered": 0,
            "refused": [],
            "left_out": [nifty100],
            "skipped": {"misnamed": 2, "partial": 1, "wrong_year": 1},
            "unreadable": [],
        })
    );
    let rebuild = &report["rebuild"];
    assert_eq!(rebuild["reproduced"], true, "{rebuild}");
    assert_eq!(rebuild["source_days"], 21);
    assert_eq!(rebuild["keys"], 281 + CANDLE_KEYS);
    let golden = fs::read(fixtures().join("registry/registry.v1.candles.log")).unwrap();
    let written = fs::read(registry.path().join("registry.v1.log")).unwrap();
    assert_eq!(written[16..], golden[16..]);
    let (code, again) = register_with(archive.path(), registry.path(), Some(&ohlc()));
    assert_eq!(code, Some(0), "{again}");
    assert_eq!(again["candles"]["already_registered"], 13);
    assert_eq!(again["candles"]["source_days"], 0);
}

#[test]
fn without_a_candle_root_the_candle_batches_stand_but_the_rebuild_names_the_first() {
    let archive = three_roots();
    let registry = tempfile::tempdir().unwrap();
    register_with(archive.path(), registry.path(), Some(&ohlc()));
    let (code, report) = register_with(archive.path(), registry.path(), None);
    assert_eq!(code, Some(1), "{report}");
    assert_eq!(report["candles"], Value::Null);
    let difference = &report["rebuild"]["difference"];
    assert_eq!(difference["source"], "OHLC/1MIN/INDEX/NSE/INDIAVIX");
    assert_eq!(difference["date"], "2018-03-01");
}

#[test]
fn a_refused_candle_file_fails_the_check_and_is_named() {
    let archive = three_roots();
    let candles = tempfile::tempdir().unwrap();
    let relative = "1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst";
    let target = candles.path().join(relative);
    fs::create_dir_all(target.parent().unwrap()).unwrap();
    fs::copy(
        fixtures().join("candles/broken/torn_tail").join(relative),
        target,
    )
    .unwrap();
    let registry = tempfile::tempdir().unwrap();
    let root = candles.path().display().to_string();
    let (code, report) = register_with(archive.path(), registry.path(), Some(&root));
    assert_eq!(code, Some(1), "{report}");
    let refused = &report["candles"]["refused"][0];
    assert_eq!(refused["source"], "OHLC/1MIN/CHAIN/NSE/NIFTY");
    assert_eq!(refused["date"], "2026-10-29");
    assert_eq!(refused["error"]["kind"], "torn_tail");
    assert_eq!(report["rebuild"]["reproduced"], true);
}

#[test]
fn registry_check_registers_the_candle_root_and_keeps_its_dates_out_of_the_new_dates() {
    let archive = three_roots();
    let data = tempfile::tempdir().unwrap();
    let folder = registry::folder(data.path());
    let inputs = job_market::MarketInputs {
        data: data.path().to_path_buf(),
        sessions: Vec::new(),
        rates: Vec::new(),
        again: None,
    };
    let stop = AtomicBool::new(false);
    let candles = fixtures().join("candles/OHLC");
    let summary =
        registry::register(archive.path(), Some(&candles), &folder, &inputs, &stop).unwrap();
    assert_eq!(summary["candles"]["source_days"], 13);
    assert_eq!(summary["candles"]["new_keys"], CANDLE_KEYS);
    assert_eq!(summary["candles"]["left_out"][0]["days"], 1);
    assert_eq!(
        summary["new_dates"],
        json!(["2026-08-27", "2026-08-31", "2026-09-01", "2026-10-29"])
    );
    let log = read_log(&fs::read(folder.join("registry.v1.log")).unwrap()).registry;
    assert!(log.is_registered(date!(2018 - 03 - 01), "OHLC/1MIN/INDEX/NSE/NIFTY"));
    let none = registry::register(archive.path(), None, &folder, &inputs, &stop).unwrap();
    assert_eq!(none["candles"], Value::Null);
}
