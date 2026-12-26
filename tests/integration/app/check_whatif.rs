use crate::process::run_to_exit;
use std::fs;
use std::path::{Path, PathBuf};

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");
const COMMIT: &str = "26f8afb0c1d2";
const ADMIN: &str = r#"{
  "market_sessions": [
    {"id": 1, "exchange": "NSE", "segment": "cm", "open": "09:15:00", "close": "15:30:00",
     "expiring_index_close": null, "effective_from": "2010-01-01"},
    {"id": 2, "exchange": "NSE", "segment": "fo", "open": "09:15:00", "close": "15:30:00",
     "expiring_index_close": null, "effective_from": "2010-01-01"}],
  "risk_free_rates": [{"id": 1, "effective_from": "2010-01-01", "rate_ppb": 60000000}]
}"#;

fn what_if() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/WHATIF")
}

fn check(place: &Path, task: &[&str]) -> (Option<i32>, String, String) {
    let (candles, admin) = (what_if(), place.join("admin.json"));
    fs::write(&admin, ADMIN).unwrap();
    let out = place.join("out").display().to_string();
    let (candles, admin) = (candles.display().to_string(), admin.display().to_string());
    let mut args = vec!["check", "whatif"];
    args.extend_from_slice(task);
    args.extend_from_slice(&["--candles", &candles, "--admin", &admin]);
    args.extend_from_slice(&["--out", &out, "--commit", COMMIT, "--threads", "2"]);
    let ran = run_to_exit(BINARY, &args, &[]);
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
    (ran.status.code(), text(ran.stdout), text(ran.stderr))
}

#[test]
fn the_plan_s_own_numbers_judge_no_day_of_a_handful_and_say_why() {
    let place = tempfile::tempdir().unwrap();
    let (code, said, error) = check(place.path(), &["measure", "--underlying", "NIFTY"]);
    assert_eq!((code, said.as_str()), (Some(1), ""), "{error}");
    assert!(error.contains("no free day could be judged"), "{error}");
    assert!(error.contains("\"few_past_days\""), "{error}");
    assert!(!place.path().join("out").exists());
    let left = fs::read_dir(place.path()).unwrap().count();
    assert_eq!(left, 1, "only the admin rows stand there");
}

#[test]
fn the_spreads_by_the_plan_s_own_clock_say_which_days_have_too_few_before_them() {
    let place = tempfile::tempdir().unwrap();
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples");
    let archive = archive.display().to_string();
    let task = ["spreads", "--underlying", "NIFTY", "--archive", &archive];
    let (code, said, error) = check(place.path(), &task);
    assert_eq!((code, said.as_str()), (Some(1), ""), "{error}");
    assert!(
        error.contains("no day's bid and ask could be read"),
        "{error}"
    );
    assert!(error.contains("\"days\":7"), "{error}");
    assert!(!place.path().join("out").exists());
}

#[test]
fn an_exam_without_a_chosen_rule_is_refused_and_opens_nothing() {
    let place = tempfile::tempdir().unwrap();
    let rule = place.path().join("rule.json").display().to_string();
    let record = place.path().join("openings.json");
    fs::write(&record, "[]").unwrap();
    let openings = record.display().to_string();
    let task = [
        "exam",
        "--question",
        "rule_2024",
        "--rule",
        &rule,
        "--openings",
        &openings,
        "--open",
    ];
    let (code, _, error) = check(place.path(), &task);
    assert_eq!(code, Some(1), "{error}");
    assert!(error.contains("rule.json: no rule"), "{error}");
    let left = fs::read_dir(place.path()).unwrap().count();
    assert_eq!(left, 2, "{error}");
    assert_eq!(fs::read_to_string(&record).unwrap(), "[]");
}

#[test]
fn a_question_the_exam_does_not_know_is_a_usage_error() {
    let place = tempfile::tempdir().unwrap();
    let task = ["exam", "--question", "rule_2025", "--rule", "/r/rule.json"];
    let (code, _, error) = check(place.path(), &task);
    assert_eq!(code, Some(2));
    assert!(error.contains("rule_2025"), "{error}");
}
