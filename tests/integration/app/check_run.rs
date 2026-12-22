use crate::app::{START, TestApp};
use crate::builder::{ended, examples, start};
use crate::process::run_to_exit;
use crate::runs::{RUNS, post_run, run_body};
use crate::strategy::{create, example_a};
use reqwest::Method;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};
use uuid::Uuid;

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");
const FROM: &str = "2026-10-19";
const TO: &str = "2026-10-28";
pub const DUMP: &str = "select json_build_object(\
    'market_sessions', coalesce((select json_agg(t order by id) from market_sessions t), '[]'), \
    'risk_free_rates', coalesce((select json_agg(t order by id) from risk_free_rates t), '[]'), \
    'lot_sizes', coalesce((select json_agg(t order by id) from lot_sizes t), '[]'), \
    'charge_rates', coalesce((select json_agg(t order by id) from charge_rates t), '[]'))::jsonb";

pub struct Files {
    folder: tempfile::TempDir,
}

impl Files {
    pub fn new() -> Self {
        Self {
            folder: tempfile::tempdir().unwrap(),
        }
    }

    pub fn write(&self, name: &str, value: &Value) -> PathBuf {
        let path = self.folder.path().join(name);
        fs::write(&path, value.to_string()).unwrap();
        path
    }

    pub fn out(&self) -> PathBuf {
        self.folder.path().to_path_buf()
    }
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

fn check_run(
    admin: &Path,
    strategy: &Path,
    range: (&str, &str),
    out: &Path,
    adjustment: Option<&Path>,
) -> (Option<i32>, Value, String) {
    let files = [admin, strategy, out];
    check_run_with(files, range, adjustment, &[])
}

pub fn check_run_with(
    files: [&Path; 3],
    range: (&str, &str),
    adjustment: Option<&Path>,
    flags: &[&str],
) -> (Option<i32>, Value, String) {
    check_run_on(&examples(), files, range, adjustment, flags)
}

fn check_run_on(
    archive: &Path,
    [admin, strategy, out]: [&Path; 3],
    range: (&str, &str),
    adjustment: Option<&Path>,
    flags: &[&str],
) -> (Option<i32>, Value, String) {
    let examples = text(archive);
    let (admin, strategy, out) = (text(admin), text(strategy), text(out));
    let mut args = vec![
        "check",
        "run",
        "--archive",
        &examples,
        "--admin",
        &admin,
        "--strategy",
        &strategy,
        "--from",
        range.0,
        "--to",
        range.1,
        "--out",
        &out,
    ];
    let adjustment = adjustment.map(text);
    if let Some(adjustment) = &adjustment {
        args.extend(["--adjustment", adjustment.as_str()]);
    }
    args.extend(flags);
    let output = run_to_exit(BINARY, &args, &[]);
    let report = serde_json::from_slice(&output.stdout).unwrap_or(Value::Null);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    (output.status.code(), report, stderr)
}

pub async fn done_run(app: &TestApp) -> (Uuid, Value) {
    let admin = app.admin().await;
    let created = create(app, &admin, "example A", example_a()).await;
    let strategy: Uuid = created.body["id"].as_str().unwrap().parse().unwrap();
    let mut body = run_body(strategy, FROM, TO);
    body["capital_paise"] = Value::Null;
    let posted = post_run(app, &admin, body).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(app, run).await, ("done".to_string(), None));
    let settings = json!({"settings": {"slippage_pct": "1.5",
        "vix": {"op": "above", "value_x100": 1500, "at": "entry"}, "weekdays": ["mon", "wed", "thu"]}});
    let path = format!("{RUNS}/{run}/adjustments");
    let adjusted = app.call(Method::POST, &path, &admin, Some(settings)).await;
    assert_eq!(adjusted.status, 201, "{}", adjusted.text);
    (run, adjusted.body)
}

async fn served(app: &TestApp, run: Uuid) -> (Value, Value) {
    let admin = app.admin().await;
    let metrics = app
        .call(
            Method::GET,
            &format!("{RUNS}/{run}/metrics?adjustment=base"),
            &admin,
            None,
        )
        .await;
    let summary: Value = sqlx::query_scalar(
        "select progress from jobs where kind = 'builder_run' and target->>'run_id' = $1",
    )
    .bind(run.to_string())
    .fetch_one(&app.pool)
    .await
    .unwrap();
    (metrics.body["metrics"].clone(), summary)
}

#[tokio::test]
async fn check_run_reports_what_the_builder_job_and_an_adjustment_computed_over_the_same_rows() {
    let app = start(START, &examples()).await;
    let (run, adjusted) = done_run(&app).await;
    let (base, summary) = served(&app, run).await;
    let rows: Value = sqlx::query_scalar(DUMP).fetch_one(&app.pool).await.unwrap();
    let settings: Value = sqlx::query_scalar("select settings from run_adjustments")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    let files = Files::new();
    let admin = files.write("admin-rows.json", &rows);
    let strategy = files.write("example-a.json", &example_a());
    let adjustment = files.write("vix.json", &settings);
    let (code, report, stderr) = check_run(
        &admin,
        &strategy,
        (FROM, TO),
        &files.out(),
        Some(&adjustment),
    );
    app.stop().await;
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(report["underlying"], "NIFTY");
    assert_eq!(
        (&report["date_from"], &report["date_to"]),
        (&json!(FROM), &json!(TO))
    );
    assert_eq!(report["base"]["metrics"], base);
    assert_eq!(report["days_total"], summary["days_total"]);
    assert_eq!(report["days_traded"], summary["days_traded"]);
    assert_eq!(report["left_out"], summary["left_out"]);
    assert_eq!(report["rows"], summary["rows"]);
    let mut expected = adjusted["metrics"].clone();
    expected.as_object_mut().unwrap().remove("family_trials");
    assert_eq!(report["adjustment"]["settings"], settings);
    assert_eq!(report["adjustment"]["metrics"], expected);
    assert_ne!(report["adjustment"]["metrics"], report["base"]["metrics"]);
    let largest = &report["largest_day"];
    let days: Vec<String> = ["2026-10-19", "2026-10-20", "2026-10-21", "2026-10-22"]
        .into_iter()
        .chain(["2026-10-23", "2026-10-26", "2026-10-28"])
        .map(String::from)
        .collect();
    assert!(
        days.contains(&largest["date"].as_str().unwrap().to_string()),
        "{largest}"
    );
    let bytes = largest["bytes"].as_u64().unwrap();
    assert!(bytes > 0 && bytes < report["day_budget_bytes"].as_u64().unwrap());
    assert!(report["peak_rss_kib"].as_u64().unwrap() * 1024 > bytes);
    assert_eq!(report["days_opened_cold"], json!(0));
    for phase in ["run_ms", "adjust_ms", "wall_ms"] {
        assert!(report["timing"][phase].as_f64().is_some(), "{phase}");
    }
    assert!(files.out().join("run").join("metrics.json").is_file());
    assert!(
        stderr.contains("check run: NIFTY 2026-10-19 to 2026-10-28"),
        "{stderr}"
    );
}

#[tokio::test]
async fn a_range_the_catalogue_cannot_back_exits_1_with_its_reasons_and_writes_no_run() {
    let app = start(START, &examples()).await;
    let (run, _) = done_run(&app).await;
    let rows: Value = sqlx::query_scalar(DUMP).fetch_one(&app.pool).await.unwrap();
    let files = Files::new();
    let admin = files.write("admin-rows.json", &rows);
    let strategy = files.write("example-a.json", &example_a());
    let range = ("2025-01-01", "2025-01-31");
    let (code, report, stderr) = check_run(&admin, &strategy, range, &files.out(), None);
    assert_eq!(code, Some(1), "{stderr} {run}");
    assert_eq!(report["refused"]["code"], "not_backtestable");
    assert_eq!(
        report["refused"]["reasons"],
        json!([{"code": "no_days", "instrument": "options", "from": "2025-01-01", "to": "2025-01-31",
                "message": "the archive holds no options day of NIFTY from 2025-01-01 to 2025-01-31"}])
    );
    assert!(report["base"].is_null());
    assert!(!files.out().join("run").exists());
    let no_lots = files.write(
        "no-lots.json",
        &json!({"market_sessions": rows["market_sessions"],
        "charge_rates": rows["charge_rates"]}),
    );
    let (code, report, _) = check_run(&no_lots, &strategy, (FROM, TO), &files.out(), None);
    app.stop().await;
    assert_eq!(code, Some(1));
    assert_eq!(report["refused"]["reasons"][0]["code"], "no_lot_size");
}

#[test]
fn a_missing_folder_an_existing_run_and_a_file_that_is_no_document_are_usage_errors() {
    let files = Files::new();
    let strategy = files.write("example-a.json", &example_a());
    let admin = files.write("admin-rows.json", &json!({}));
    let range = (FROM, TO);
    let missing = files.out().join("absent");
    let (code, _, stderr) = check_run(&admin, &strategy, range, &missing, None);
    assert_eq!(code, Some(2));
    assert!(stderr.contains("does not exist"), "{stderr}");
    fs::create_dir(files.out().join("run")).unwrap();
    let (code, _, stderr) = check_run(&admin, &strategy, range, &files.out(), None);
    assert_eq!(code, Some(2));
    assert!(stderr.contains("already exists"), "{stderr}");
    fs::remove_dir(files.out().join("run")).unwrap();
    let not_a_document = files.write("broken.json", &json!({"schema_version": 1}));
    let (code, _, stderr) = check_run(&admin, &not_a_document, range, &files.out(), None);
    assert_eq!(code, Some(2));
    assert!(stderr.contains("is no valid strategy document"), "{stderr}");
    let rows_list = files.write("list.json", &json!([]));
    let (code, _, stderr) = check_run(&rows_list, &strategy, range, &files.out(), None);
    assert_eq!(code, Some(2));
    assert!(stderr.contains("is not an admin rows file"), "{stderr}");
    let settings = files.write("settings.json", &json!({"slippage_pct": "1.5"}));
    let (code, _, stderr) = check_run(&admin, &strategy, range, &files.out(), Some(&settings));
    assert_eq!(code, Some(2));
    assert!(stderr.contains("is no adjustment's settings"), "{stderr}");
    assert!(!files.out().join("run").exists());
}

fn stored(cache: &Path, day: &str) {
    let (archive, cache) = (text(&examples()), text(cache));
    let args = [
        "check",
        "store",
        "--archive",
        &archive,
        "--cache",
        &cache,
        "--underlying",
        "NIFTY",
        "--from",
        day,
        "--to",
        day,
        "--capacity",
        "1024",
        "--codec",
        "zstd1",
        "--orientation",
        "second",
        "--limit-mib",
        "64",
    ];
    let output = run_to_exit(BINARY, &args, &[]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{stderr}");
}

#[tokio::test]
async fn a_run_over_a_store_missing_a_day_names_it() {
    let app = start(START, &examples()).await;
    let rows: Value = sqlx::query_scalar(DUMP).fetch_one(&app.pool).await.unwrap();
    app.stop().await;
    let files = Files::new();
    let admin = files.write("admin-rows.json", &rows);
    let strategy = files.write("example-a.json", &example_a());
    let range = ("2026-10-19", "2026-10-20");
    let cache = tempfile::tempdir().unwrap();
    let cached = text(cache.path());
    let archive_days = |flags: &[&str]| {
        let out = tempfile::tempdir().unwrap();
        let paths = [admin.as_path(), strategy.as_path(), out.path()];
        let (code, report, stderr) = check_run_with(paths, range, None, flags);
        assert_eq!(code, Some(0), "{stderr}");
        report["archive_days"].clone()
    };
    assert_eq!(archive_days(&[]), Value::Null);
    stored(cache.path(), "2026-10-19");
    assert_eq!(archive_days(&["--cache", &cached]), json!(1));
    stored(cache.path(), "2026-10-20");
    assert_eq!(archive_days(&["--cache", &cached]), json!(0));
}

#[tokio::test]
async fn an_index_option_run_scans_no_matrix_day() {
    let app = start(START, &examples()).await;
    let rows: Value = sqlx::query_scalar(DUMP).fetch_one(&app.pool).await.unwrap();
    app.stop().await;
    let files = Files::new();
    let admin = files.write("admin-rows.json", &rows);
    let strategy = files.write("example-a.json", &example_a());
    let out = tempfile::tempdir().unwrap();
    let archive = examples().join("matrix-runs/regular");
    let paths = [admin.as_path(), strategy.as_path(), out.path()];
    let range = ("2026-10-29", "2026-10-30");
    let (_, report, stderr) = check_run_on(&archive, paths, range, None, &[]);
    let scanned = &report["scanned"];
    assert_eq!(scanned["matrix_days"], json!(0), "{report} {stderr}");
    assert_eq!(scanned["chain_days"], json!(2), "{report} {stderr}");
}
