use crate::process::run_to_exit;
use serde_json::Value;
use std::path::{Path, PathBuf};

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles")
}

fn manifest() -> Value {
    serde_json::from_str(&std::fs::read_to_string(fixtures().join("manifest.json")).unwrap())
        .unwrap()
}

fn check(root: &Path, extra: &[&str]) -> (Option<i32>, Value) {
    let path = root.display().to_string();
    let mut args = vec!["check", "candles", "--candles", &path];
    args.extend_from_slice(extra);
    let output = run_to_exit(BINARY, &args, &[]);
    let report = serde_json::from_slice(&output.stdout).unwrap_or(Value::Null);
    (output.status.code(), report)
}

fn sum(key: &str) -> u64 {
    manifest()["files"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e[key].as_u64().unwrap())
        .sum()
}

#[test]
fn every_fixture_day_is_read_and_counted() {
    let (code, report) = check(&fixtures().join("OHLC"), &[]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(
        (report["files"].as_u64(), report["files_refused"].as_u64()),
        (Some(14), Some(0))
    );
    assert_eq!(report["frames"].as_u64(), Some(sum("frames")));
    assert_eq!(report["compressed_bytes"].as_u64(), Some(sum("bytes")));
    assert_eq!(report["body_bytes"].as_u64(), Some(sum("body_bytes")));
    assert_eq!(report["refused_frames"], serde_json::json!({}));
    assert_eq!(
        report["skipped"],
        serde_json::json!({"partial": 1, "wrong_year": 1, "misnamed": 2})
    );
    assert_eq!(
        report["segments"]["CHAIN"],
        serde_json::json!({"files": 2, "frames": 385})
    );
    assert!(report["vm_hwm_kib"].as_u64().unwrap() > 0);
    assert!(report["decode_ms"].is_u64());
}

#[test]
fn a_refused_file_is_named_and_exits_1() {
    let root = fixtures().join("broken/zstd_checksum");
    let (code, report) = check(&root, &[]);
    assert_eq!(code, Some(1), "{report}");
    assert_eq!(report["files_refused"].as_u64(), Some(1));
    let refused = &report["refused"][0];
    assert_eq!(
        refused["file"],
        "1MIN/CHAIN/NSE/NIFTY/2026/2026-10-29.bin.zst"
    );
    assert_eq!(refused["kind"], "zstd");
}

#[test]
fn a_refused_frame_is_counted_by_kind_and_the_file_still_reads() {
    let (code, report) = check(&fixtures().join("broken/stamp_repeated"), &[]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(
        report["refused_frames"],
        serde_json::json!({"stamp_repeated": 1})
    );
    assert_eq!(report["frames"].as_u64(), Some(9));
}

#[test]
fn an_underlying_and_dates_narrow_the_days_read() {
    let (code, report) = check(&fixtures().join("OHLC"), &["--underlying", "SENSEX"]);
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["files"].as_u64(), Some(3));
    let (_, report) = check(
        &fixtures().join("OHLC"),
        &["--from", "2018-03-01", "--to", "2018-03-02"],
    );
    assert_eq!(report["files"].as_u64(), Some(3));
    assert_eq!(report["segments"]["INDEX"]["files"].as_u64(), Some(3));
}

#[test]
fn a_missing_root_is_named_unreadable_and_exits_1() {
    let (code, report) = check(&fixtures().join("absent"), &[]);
    assert_eq!(code, Some(1), "{report}");
    assert_eq!(report["unreadable"].as_array().unwrap().len(), 1);
    let (code, _) = check(&fixtures(), &["--from", "2026-10-29", "--to", "2026-10-28"]);
    assert_eq!(code, Some(2));
}
