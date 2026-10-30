use crate::process::run_to_exit;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Output;

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn manifest() -> Value {
    let text = std::fs::read_to_string(fixtures().join("manifest.json")).unwrap();
    serde_json::from_str(&text).unwrap()
}

fn check(args: &[&str]) -> (Option<i32>, Value, String) {
    let mut all = vec!["check", "decode"];
    all.extend_from_slice(args);
    let Output {
        status,
        stdout,
        stderr,
    } = run_to_exit(BINARY, &all, &[]);
    let report = serde_json::from_slice(&stdout).unwrap_or(Value::Null);
    (
        status.code(),
        report,
        String::from_utf8_lossy(&stderr).into_owned(),
    )
}

fn archive(root: &str) -> String {
    fixtures().join(root).display().to_string()
}

#[test]
fn the_fixture_archive_decodes_whole_and_agrees_with_the_manifest() {
    let (code, report, stderr) = check(&["--archive", &archive("archive")]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(
        stderr.contains("check decode: 6 files (0 refused), 5 days (0 refused)"),
        "{stderr}"
    );
    let manifest = manifest();
    let days = report["days"].as_array().unwrap();
    let expected: Vec<&Value> = manifest["days"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["root"] == "archive")
        .collect();
    assert_eq!(days.len(), expected.len());
    for (day, want) in days.iter().zip(expected) {
        assert_eq!(day["underlying"], want["underlying"]);
        assert_eq!(day["date"], want["date"]);
        assert_eq!(day["expiry_date"], want["expiry_date"]);
        assert_eq!(day["axis_untrusted"], want["axis_untrusted"]);
        assert_eq!(day["schema_versions"], want["schema_versions"]);
        assert_eq!(
            day["kept_frames"].as_u64(),
            Some(want["kept"].as_array().unwrap().len() as u64)
        );
        assert_eq!(day["duplicates"], want["duplicates"]);
        let segments: Vec<&Value> = day["segments"].as_array().unwrap().iter().collect();
        let files: Vec<&Value> = want["segments"].as_array().unwrap().iter().collect();
        assert_eq!(
            segments.iter().map(|s| &s["file"]).collect::<Vec<_>>(),
            files
        );
        for segment in segments {
            let path = format!("archive/{}", segment["file"].as_str().unwrap());
            let written = manifest["files"]
                .as_array()
                .unwrap()
                .iter()
                .find(|f| f["path"] == path.as_str())
                .unwrap();
            let tickvault = &written["tickvault_scan"];
            assert_eq!(segment["data_frames"], tickvault["frames"]);
            assert_eq!(
                segment["first_timestamp_ms"],
                tickvault["first_timestamp_ms"]
            );
            assert_eq!(segment["last_timestamp_ms"], tickvault["last_timestamp_ms"]);
            assert_eq!(
                segment["torn_tail"].is_null(),
                !tickvault["truncated"].as_bool().unwrap()
            );
            assert_eq!(segment["raw_bytes"], written["raw_bytes"]);
            assert_eq!(segment["records"], written["records"]);
        }
    }
    assert_eq!(report["ignored"][0]["reason"], "dotfile");
    assert_eq!(
        report["totals"]["axis_untrusted_days"]["NIFTY"],
        serde_json::json!(["2026-08-27", "2026-08-31"])
    );
}

#[test]
fn a_file_or_a_day_refused_whole_exits_1_naming_the_refusal() {
    let (code, report, _) = check(&["--archive", &archive("broken/zstd_truncated")]);
    assert_eq!(code, Some(1));
    assert_eq!(report["days"][0]["error"]["kind"], "file_refused");
    assert_eq!(report["days"][0]["segments"][0]["error"]["kind"], "read");
    let (code, report, _) = check(&["--archive", &archive("broken/segments_disagree")]);
    assert_eq!(code, Some(1));
    assert_eq!(report["days"][0]["error"]["kind"], "segments_disagree");
    assert!(
        report["days"][0]["error"]["detail"]
            .as_str()
            .unwrap()
            .contains("2026-09-15")
    );
}

#[test]
fn frame_refusals_and_torn_tails_alone_still_exit_0() {
    let (code, report, _) = check(&["--archive", &archive("broken/torn_payload")]);
    assert_eq!(code, Some(0));
    assert_eq!(report["totals"]["torn_tails"], 1);
    let (code, report, _) = check(&["--archive", &archive("broken/vector_length")]);
    assert_eq!(code, Some(0));
    assert_eq!(report["totals"]["refusals"]["vector_length_mismatch"], 1);
}

#[test]
fn a_folder_without_indices_exits_1_with_an_empty_report() {
    let empty = tempfile::tempdir().unwrap();
    let (code, report, stderr) = check(&["--archive", &empty.path().display().to_string()]);
    assert_eq!(code, Some(1));
    assert_eq!(report["days"], serde_json::json!([]));
    assert!(stderr.contains("no INDICES folder"), "{stderr}");
}

#[test]
fn usage_errors_exit_2_and_print_no_report() {
    let fixture = archive("archive");
    let cases: [&[&str]; 4] = [
        &[],
        &[
            "--archive",
            &fixture,
            "--from",
            "2026-09-02",
            "--to",
            "2026-09-01",
        ],
        &["--archive", &fixture, "--underlying", "NOPE"],
        &["--archive", &fixture, "--underlying", "SENSEX"],
    ];
    for args in cases {
        let (code, report, stderr) = check(args);
        assert_eq!(code, Some(2), "{args:?} {stderr}");
        assert!(report.is_null(), "{args:?}");
        assert!(stderr.contains("usage: ssp-app"), "{stderr}");
    }
    let output = run_to_exit(BINARY, &["check", "frobnicate"], &[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown check: frobnicate"));
}

#[test]
fn a_name_that_is_no_underlying_s_is_refused_naming_the_rule_and_not_a_folder() {
    let fixture = archive("archive");
    let (code, report, stderr) = check(&["--archive", &fixture, "--underlying", "nifty"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(report.is_null());
    assert!(
        stderr.contains(
            "nifty is not an underlying's name: capital letters and digits, 1 to 31 bytes"
        ),
        "{stderr}"
    );
    assert!(!stderr.contains("no folder"), "{stderr}");
    let (code, report, stderr) = check(&["--archive", &fixture, "--underlying", "FOO"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(report.is_null());
    assert!(
        stderr.contains("the archive has no folder INDICES/FOO"),
        "{stderr}"
    );
}

#[test]
fn a_real_underlying_without_a_folder_names_the_missing_folder() {
    let fixture = archive("archive");
    let (code, report, stderr) = check(&["--archive", &fixture, "--underlying", "SENSEX"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(report.is_null());
    assert!(
        stderr.contains("the archive has no folder INDICES/SENSEX"),
        "{stderr}"
    );
}

#[test]
fn one_underlying_and_one_day_give_one_day() {
    let (code, report, _) = check(&[
        "--archive",
        &archive("archive"),
        "--underlying",
        "NIFTY",
        "--from",
        "2026-09-01",
        "--to",
        "2026-09-01",
    ]);
    assert_eq!(code, Some(0));
    assert_eq!(report["days"].as_array().unwrap().len(), 1);
    assert_eq!(report["days"][0]["date"], "2026-09-01");
    assert_eq!(report["filter"]["underlying"], "NIFTY");
}
