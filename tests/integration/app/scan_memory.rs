use crate::market_scan::fixtures;
use crate::process::run_to_exit;
use serde_json::Value;
use std::fs;
use std::path::Path;
use tempfile::TempDir;

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");
const SCAN_PEAK_CEILING_KIB: u64 = 131_072;
const ADDED_STOCKS: usize = 1_000;
const WIDEST_CHAIN: &str = "candles/PATH/1MIN/CHAIN/NSE/NIFTY/2026/2026-08-31.bin.zst";
const SIDS_DAY: &str = "2026/2026-10-29.bin.zst";

fn copied(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copied(&path, &target);
        } else {
            fs::copy(&path, &target).unwrap();
        }
    }
}

fn root_a() -> TempDir {
    let root = tempfile::tempdir().unwrap();
    copied(&fixtures().join("candles/SIDS"), root.path());
    root
}

fn root_b() -> TempDir {
    let root = root_a();
    let widest = fixtures().join(WIDEST_CHAIN);
    for stock in 1..=ADDED_STOCKS {
        let day = root
            .path()
            .join(format!("1MIN/CHAIN/NSE/ZZ{stock:04}"))
            .join(SIDS_DAY);
        fs::create_dir_all(day.parent().unwrap()).unwrap();
        fs::copy(&widest, &day).unwrap();
    }
    root
}

fn peak_kib(candles: &Path) -> u64 {
    let archive = fixtures().join("archive").display().to_string();
    let candles = candles.display().to_string();
    let args = [
        "check",
        "scan",
        "--archive",
        &archive,
        "--candles",
        &candles,
    ];
    let output = run_to_exit(BINARY, &args, &[]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
    let report: Value = serde_json::from_slice(&output.stdout).unwrap();
    report["vm_hwm_kib"]
        .as_u64()
        .unwrap_or_else(|| panic!("{report}"))
}

fn median_of_three(candles: &Path) -> (u64, [u64; 3]) {
    let mut runs = [peak_kib(candles), peak_kib(candles), peak_kib(candles)];
    let seen = runs;
    runs.sort_unstable();
    (runs[1], seen)
}

#[test]
fn the_scan_and_catalogue_over_the_candle_fixtures_stay_under_their_ceiling() {
    let root = root_a();
    let (median, runs) = median_of_three(root.path());
    assert!(
        median <= SCAN_PEAK_CEILING_KIB,
        "median {median} KiB of {runs:?} over the ceiling {SCAN_PEAK_CEILING_KIB} KiB"
    );
}

#[test]
fn the_scan_does_not_grow_with_the_contracts_its_files_hold() {
    let (a, b) = (root_a(), root_b());
    let (median_a, runs_a) = median_of_three(a.path());
    let (median_b, runs_b) = median_of_three(b.path());
    let allowance = 1_024 + median_a / 20;
    assert!(
        median_b <= median_a + allowance,
        "A {runs_a:?}, B {runs_b:?}: B's median {median_b} KiB is over A's {median_a} + {allowance}"
    );
}
