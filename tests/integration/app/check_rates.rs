use crate::process::run_to_exit;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");

fn fixture(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/rates")
        .join(case)
}

fn check(rates: &Path, admin: &Path) -> (Option<i32>, Value) {
    let (rates, admin) = (rates.display().to_string(), admin.display().to_string());
    let args = ["check", "rates", "--rates", &rates, "--admin", &admin];
    let output = run_to_exit(BINARY, &args, &[]);
    let report = serde_json::from_slice(&output.stdout).unwrap_or(Value::Null);
    (output.status.code(), report)
}

fn case(name: &str) -> (Option<i32>, Value) {
    check(&fixture(name), &fixture(name).join("admin.json"))
}

fn listing(tree: &Path) -> Vec<(PathBuf, u64)> {
    let mut found: Vec<_> = fs::read_dir(tree)
        .unwrap()
        .map(|entry| {
            let entry = entry.unwrap();
            (entry.path(), entry.metadata().unwrap().len())
        })
        .collect();
    found.sort();
    found
}

#[test]
fn a_table_that_agrees_exits_0_with_its_plan() {
    let (code, report) = case("agree");
    assert_eq!(code, Some(0), "{report}");
    assert_eq!(report["plan"]["agree"][0]["effective_from"], "2026-10-07");
    assert_eq!(report["plan"]["enter"], serde_json::json!([]));
    assert_eq!(report["newest_observation"]["week_ended"], "2026-11-27");
    assert_eq!(report["sha256"]["changes"].as_str().map(str::len), Some(64));
    assert_eq!(
        (report["changes"].as_u64(), report["rows"].as_u64()),
        (Some(1), Some(2))
    );
}

#[test]
fn each_finding_exits_3_and_is_named() {
    let kinds = |report: &Value| -> Vec<String> {
        report["plan"]["disagreements"]
            .as_array()
            .unwrap()
            .iter()
            .map(|found| found["kind"].as_str().unwrap().to_string())
            .collect()
    };
    let (code, report) = case("forward");
    assert_eq!(code, Some(3), "{report}");
    assert_eq!(report["plan"]["enter"][0]["effective_from"], "2026-10-07");
    let (code, report) = case("same_date");
    assert_eq!(code, Some(3));
    assert_eq!(kinds(&report)[0], "same_date");
    let (code, report) = case("history");
    assert_eq!(code, Some(3));
    assert_eq!(kinds(&report)[0], "not_entered");
    let (code, report) = case("observed");
    assert_eq!(code, Some(3));
    assert_eq!(kinds(&report), ["observed"]);
    let (code, report) = case("undated");
    assert_eq!(code, Some(3));
    assert_eq!(
        report["plan"]["undated"][0]["change"]["basis"],
        "unknown_date"
    );
}

#[test]
fn a_refused_folder_or_table_exits_1_and_says_why() {
    let admin = fixture("agree").join("admin.json");
    let (code, report) = check(&fixture("torn"), &admin);
    assert_eq!(code, Some(1), "{report}");
    assert!(
        report["refused"]
            .as_str()
            .unwrap()
            .starts_with("observations.jsonl line 2")
    );
    let (code, report) = check(&fixture("badjson"), &admin);
    assert_eq!(code, Some(1));
    assert!(
        report["refused"]
            .as_str()
            .unwrap()
            .starts_with("changes.json")
    );
    let (code, report) = check(&fixture("agree"), &fixture("agree").join("no-such.json"));
    assert_eq!(code, Some(1));
    assert!(report["refused"].as_str().unwrap().contains("no-such.json"));
}

#[test]
fn the_check_writes_nothing() {
    let before = listing(&fixture("forward"));
    let (code, _) = case("forward");
    assert_eq!(code, Some(3));
    assert_eq!(listing(&fixture("forward")), before);
}

#[test]
fn a_missing_flag_is_a_usage_error() {
    let rates = fixture("agree").display().to_string();
    let output = run_to_exit(BINARY, &["check", "rates", "--rates", &rates], &[]);
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("check rates needs --admin"));
}
