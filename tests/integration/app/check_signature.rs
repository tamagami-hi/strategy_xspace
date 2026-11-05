use crate::process::run_to_exit;
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");
const SPOT_BASE: f64 = 2_456_705.0;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn admin_rows(root: &Path, effective_from: &str) -> PathBuf {
    let path = root.join("admin-rows.json");
    let rows = json!({"market_sessions": [{
        "id": 1, "exchange": "NSE", "segment": "fo", "open": "09:15:00", "close": "15:30:00",
        "expiring_index_close": null, "effective_from": effective_from
    }]});
    fs::write(&path, rows.to_string()).unwrap();
    path
}

fn check(archive: &Path, admin: &Path, extra: &[&str]) -> (Option<i32>, Value, String) {
    let (archive, admin) = (archive.display().to_string(), admin.display().to_string());
    let mut args = vec![
        "check",
        "signature",
        "--archive",
        &archive,
        "--admin",
        &admin,
    ];
    args.extend_from_slice(extra);
    let output = run_to_exit(BINARY, &args, &[]);
    (
        output.status.code(),
        serde_json::from_slice(&output.stdout).unwrap_or(Value::Null),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

fn squares(marks: &[(f64, f64)]) -> f64 {
    marks
        .iter()
        .map(|(from, to)| ((SPOT_BASE + to) / (SPOT_BASE + from)).ln().powi(2))
        .sum()
}

fn near(found: &Value, expected: f64) {
    let found = found.as_f64().unwrap();
    assert!(
        (found - expected).abs() <= 1e-9 * expected,
        "{found} against {expected}"
    );
}

fn one_day_of(report: &Value) -> &Value {
    let underlyings = report["underlyings"].as_array().unwrap();
    assert_eq!(underlyings.len(), 1);
    assert_eq!(underlyings[0]["underlying"], "NIFTY");
    assert_eq!(underlyings[0]["days_used"], 1);
    &underlyings[0]
}

#[test]
fn a_fixture_day_gives_the_points_worked_by_hand_from_its_spots() {
    let root = tempfile::tempdir().unwrap();
    let admin = admin_rows(root.path(), "2024-10-01");
    let (code, report, stderr) = check(
        &fixtures().join("archive"),
        &admin,
        &[
            "--underlying",
            "NIFTY",
            "--from",
            "2026-09-01",
            "--to",
            "2026-09-01",
        ],
    );
    assert_eq!(code, Some(0), "{stderr}");
    let points = one_day_of(&report)["points"].as_array().unwrap();
    let one = squares(&[
        (1.0, 3.0),
        (3.0, 5.0),
        (8.0, 9.0),
        (9.0, 13.0),
        (13.0, 12.0),
        (12.0, 11.0),
        (11.0, 14.0),
        (14.0, 15.0),
        (15.0, 16.0),
    ]);
    assert_eq!(points[0]["interval_seconds"], 1);
    assert_eq!(points[0]["days"], 1);
    assert_eq!(points[0]["returns"], 9);
    near(&points[0]["realised_variance"], one);
    let two = squares(&[
        (1.0, 5.0),
        (1.0, 3.0),
        (3.0, 5.0),
        (8.0, 13.0),
        (13.0, 11.0),
        (11.0, 15.0),
        (15.0, 16.0),
        (8.0, 9.0),
        (9.0, 12.0),
        (12.0, 14.0),
        (14.0, 16.0),
    ]);
    assert_eq!(points[1]["interval_seconds"], 2);
    assert_eq!(points[1]["returns"], 7);
    near(&points[1]["realised_variance"], two / 2.0);
    let five = 4.0 * squares(&[(1.0, 5.0)])
        + squares(&[
            (1.0, 3.0),
            (3.0, 5.0),
            (8.0, 14.0),
            (14.0, 16.0),
            (8.0, 9.0),
            (9.0, 15.0),
            (15.0, 16.0),
            (8.0, 13.0),
            (13.0, 16.0),
            (8.0, 12.0),
            (12.0, 16.0),
            (8.0, 11.0),
            (11.0, 16.0),
        ]);
    assert_eq!(points[2]["interval_seconds"], 5);
    assert_eq!(points[2]["returns"], 3);
    near(&points[2]["realised_variance"], five / 5.0);
    let ten = 9.0 * squares(&[(1.0, 5.0)])
        + 4.0 * squares(&[(8.0, 16.0)])
        + squares(&[
            (1.0, 3.0),
            (3.0, 5.0),
            (8.0, 9.0),
            (9.0, 16.0),
            (8.0, 13.0),
            (13.0, 16.0),
            (8.0, 12.0),
            (12.0, 16.0),
            (8.0, 11.0),
            (11.0, 16.0),
            (8.0, 14.0),
            (14.0, 16.0),
            (8.0, 15.0),
            (15.0, 16.0),
        ]);
    assert_eq!(points[3]["interval_seconds"], 10);
    assert_eq!(points[3]["returns"], 0);
    near(&points[3]["realised_variance"], ten / 10.0);
    assert!(points.iter().all(|point| point["days"] == 1));
    assert_eq!(report["date_from"], "2026-09-01");
}

#[test]
fn schema_one_days_stay_out_and_each_index_is_reported_alone() {
    let root = tempfile::tempdir().unwrap();
    let admin = admin_rows(root.path(), "2024-10-01");
    let (code, report, stderr) = check(&fixtures().join("archive"), &admin, &[]);
    assert_eq!(code, Some(0), "{stderr}");
    let underlyings = report["underlyings"].as_array().unwrap();
    assert_eq!(underlyings[0]["underlying"], "BANKNIFTY");
    assert_eq!(underlyings[0]["days_used"], 1);
    assert_eq!(underlyings[0]["left_out"], json!([]));
    assert_eq!(underlyings[1]["underlying"], "NIFTY");
    assert_eq!(underlyings[1]["days_used"], 2);
    let left_out = underlyings[1]["left_out"].as_array().unwrap();
    let dates: Vec<&str> = left_out
        .iter()
        .map(|day| day["date"].as_str().unwrap())
        .collect();
    assert_eq!(dates, ["2026-08-27", "2026-08-31"]);
    assert!(left_out.iter().all(|day| day["reason"] == "axis_untrusted"));
    assert!(report["peak_rss_kib"].as_u64().unwrap() > 0);
}

#[test]
fn a_day_before_any_session_row_is_left_out_with_its_reason() {
    let root = tempfile::tempdir().unwrap();
    let admin = admin_rows(root.path(), "2026-10-01");
    let (code, report, stderr) = check(
        &fixtures().join("archive"),
        &admin,
        &["--underlying", "NIFTY", "--from", "2026-09-01"],
    );
    assert_eq!(code, Some(0), "{stderr}");
    let measured = one_day_of(&report);
    assert_eq!(measured["left_out"][0]["date"], "2026-09-01");
    assert_eq!(measured["left_out"][0]["reason"], "no_session");
}

#[test]
fn a_day_that_cannot_be_read_is_left_out_and_nothing_used_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("archive/INDICES/NIFTY");
    fs::create_dir_all(&folder).unwrap();
    fs::write(folder.join("2026-09-02.bin.zst"), b"not a day").unwrap();
    let admin = admin_rows(root.path(), "2024-10-01");
    let (code, report, _) = check(&root.path().join("archive"), &admin, &[]);
    assert_eq!(code, Some(1));
    assert_eq!(report["underlyings"][0]["days_used"], 0);
    assert_eq!(report["underlyings"][0]["left_out"][0]["reason"], "refused");
}

#[test]
fn an_admin_file_that_cannot_be_read_is_a_usage_error() {
    let root = tempfile::tempdir().unwrap();
    let (code, _, stderr) = check(
        &fixtures().join("archive"),
        &root.path().join("missing.json"),
        &[],
    );
    assert_eq!(code, Some(2));
    assert!(stderr.contains("could not read"), "{stderr}");
}

#[test]
fn an_archive_with_no_indices_folder_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let admin = admin_rows(root.path(), "2024-10-01");
    let (code, _, _) = check(&root.path().join("nothing"), &admin, &[]);
    assert_eq!(code, Some(1));
}
