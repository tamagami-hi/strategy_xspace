use crate::db::TestDatabase;
use crate::market_scan::{fixtures, three_roots};
use crate::process::run_to_exit;
use serde_json::Value;
use ssp_app::catalogue::{Catalogues, Sources};
use ssp_app::jobs::{market as job_market, market_scan};
use ssp_core::catalogue::build::Query;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::SystemTime;

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");

fn listing(root: &Path, into: &mut BTreeMap<PathBuf, SystemTime>) {
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        let modified = fs::metadata(&path).unwrap().modified().unwrap();
        into.insert(path.clone(), modified);
        if path.is_dir() {
            listing(&path, into);
        }
    }
}

fn snapshot(roots: &[&Path]) -> BTreeMap<PathBuf, SystemTime> {
    let mut found = BTreeMap::new();
    for root in roots {
        listing(root, &mut found);
    }
    found
}

fn checked(archive: &Path, candles: &Path) -> (Option<i32>, String, String) {
    let (archive, candles) = (archive.display().to_string(), candles.display().to_string());
    let args = [
        "check",
        "scan",
        "--archive",
        &archive,
        "--candles",
        &candles,
    ];
    let output = run_to_exit(BINARY, &args, &[]);
    let stdout = String::from_utf8_lossy(&output.stdout).into_owned();
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    (output.status.code(), stdout, stderr)
}

#[tokio::test]
async fn check_scan_prints_the_scan_the_job_makes_and_writes_nothing() {
    let (archive, candles) = (fixtures().join("archive"), fixtures().join("candles/SIDS"));
    let before = snapshot(&[&archive, &candles]);
    let (code, stdout, stderr) = checked(&archive, &candles);
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(stdout.lines().count(), 1, "{stdout}");
    let report: Value = serde_json::from_str(&stdout).unwrap();
    assert!(report["vm_hwm_kib"].as_u64().unwrap() > 0, "{report}");
    assert_eq!(snapshot(&[&archive, &candles]), before);
    assert!(!archive.join("registry").exists() && !candles.join("registry").exists());
    let (database, pool) = TestDatabase::migrated().await;
    let data = tempfile::tempdir().unwrap();
    let inputs = job_market::MarketInputs {
        data: data.path().to_path_buf(),
        sessions: Vec::new(),
        rates: Vec::new(),
        again: None,
    };
    let stop = Arc::new(AtomicBool::new(false));
    let job = market_scan::scan(&pool, &archive, Some(&candles), &inputs, &stop)
        .await
        .unwrap();
    for field in [
        "new_dates",
        "indices_found",
        "scanned",
        "accepted",
        "refused",
        "left_out",
    ] {
        assert_eq!(report[field], job[field], "{field}");
    }
    let candle_fields = ["root", "dates", "listed", "refused", "left_out", "skipped"];
    for field in candle_fields {
        assert_eq!(report["candles"][field], job["candles"][field], "{field}");
    }
    let records: Vec<(String, String)> =
        sqlx::query_as("select source, state from source_days where kind <> 'candle'")
            .fetch_all(&pool)
            .await
            .unwrap();
    let sources = report["sources"].as_object().unwrap();
    let counted: u64 = sources
        .values()
        .map(|fields| {
            ["accepted", "refused", "left_out"]
                .iter()
                .map(|state| fields[*state].as_u64().unwrap())
                .sum::<u64>()
        })
        .sum();
    assert_eq!(counted, records.len() as u64);
    let nifty = &sources["INDICES/NIFTY"];
    assert!(nifty["frames"].as_u64().unwrap() > 0, "{nifty}");
    assert!(nifty["schema_version"].is_u64(), "{nifty}");
    database.drop(Some(pool)).await;
}

#[tokio::test]
async fn check_scan_counts_the_catalogue_the_app_builds_from_its_records() {
    let (archive, candles) = (three_roots(), fixtures().join("candles/SIDS"));
    let (code, stdout, stderr) = checked(archive.path(), &candles);
    assert_eq!(code, Some(0), "{stderr}");
    let report: Value = serde_json::from_str(&stdout).unwrap();
    let (database, pool) = TestDatabase::migrated().await;
    let data = tempfile::tempdir().unwrap();
    let inputs = job_market::MarketInputs {
        data: data.path().to_path_buf(),
        sessions: Vec::new(),
        rates: Vec::new(),
        again: None,
    };
    let stop = Arc::new(AtomicBool::new(false));
    market_scan::scan(&pool, archive.path(), None, &inputs, &stop)
        .await
        .unwrap();
    let sources = Sources {
        archive: archive.path().to_path_buf(),
        registry: data.path().join("registry"),
        candles: None,
    };
    let catalogues = Catalogues::default();
    let now = time::OffsetDateTime::UNIX_EPOCH;
    catalogues.rebuild(&pool, &sources, now).await.unwrap();
    let built = catalogues.answer(&Query::default()).unwrap();
    let instruments: usize = built
        .underlyings
        .iter()
        .map(|one| one.instruments.len())
        .sum();
    let counted = serde_json::json!({
        "underlyings": built.underlyings.len(),
        "instruments": instruments,
    });
    assert_eq!(report["catalogue"], counted, "{report}");
    assert!(built.underlyings.iter().any(|one| one.name == "M&M"));
    database.drop(Some(pool)).await;
}

#[test]
fn check_register_is_gone_and_check_scan_needs_the_archive() {
    let output = run_to_exit(BINARY, &["check", "register", "--archive", "a"], &[]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("unknown check: register"), "{stderr}");
    let output = run_to_exit(BINARY, &["check", "scan"], &[]);
    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("check scan needs --archive"), "{stderr}");
}
