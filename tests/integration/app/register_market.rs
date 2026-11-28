use crate::process::run_to_exit;
use crate::register_matrix::three_roots;
use serde_json::{Value, json};
use ssp_core::registry::market::MarketRow;
use ssp_core::results::table::read_table;
use std::fs;
use std::path::{Path, PathBuf};

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");

fn admin_rows(folder: &Path) -> PathBuf {
    let session = |id: i64, exchange: &str| {
        json!({"id": id, "exchange": exchange, "segment": "fo", "open": "09:15:00",
               "close": "15:30:00", "expiring_index_close": null,
               "effective_from": "2024-10-01", "verified": false})
    };
    let rows = json!({
        "market_sessions": [session(1, "NSE"), session(2, "BSE")],
        "risk_free_rates": [{"id": 1, "effective_from": "2024-10-01", "rate_ppb": 55_000_000}]
    });
    let path = folder.join("admin-rows.json");
    fs::write(&path, rows.to_string()).unwrap();
    path
}

fn register_with(archive: &Path, registry: &Path, extra: &[&str]) -> (Option<i32>, Value, String) {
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
    args.extend_from_slice(extra);
    let output = run_to_exit(BINARY, &args, &[]);
    let report = serde_json::from_slice(&output.stdout).unwrap_or(Value::Null);
    let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
    (output.status.code(), report, stderr)
}

fn market_dates(data: &Path, underlying: &str) -> Vec<String> {
    let file = data.join(format!("market/daily/{underlying}.parquet"));
    let rows = read_table::<MarketRow>(&file).unwrap();
    rows.iter().map(|row| row.date.to_string()).collect()
}

#[test]
fn every_registered_index_day_gets_its_market_row_and_a_lost_file_is_written_again() {
    let archive = three_roots();
    let (registry, data, folder) = (
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
        tempfile::tempdir().unwrap(),
    );
    let rows = admin_rows(folder.path()).display().to_string();
    let data_path = data.path().display().to_string();
    let extra = ["--admin", rows.as_str(), "--data", data_path.as_str()];
    let (code, report, stderr) = register_with(archive.path(), registry.path(), &extra);
    assert_eq!(code, Some(0), "{stderr}");
    let market = &report["market"];
    assert_eq!(
        market["written"],
        json!({"rows": 6, "minute_rows": 6 * 375, "refused": []})
    );
    assert_eq!(
        market["files"],
        json!([
            {"underlying": "BANKNIFTY", "registered_days": 1, "rows": 1},
            {"underlying": "NIFTY", "registered_days": 4, "rows": 4},
            {"underlying": "SENSEX", "registered_days": 1, "rows": 1}
        ])
    );
    assert_eq!(market["days_without_a_row"], 0);
    assert_eq!(
        market_dates(data.path(), "NIFTY"),
        ["2026-08-27", "2026-08-31", "2026-09-01", "2026-10-29"]
    );
    let (code, again, _) = register_with(archive.path(), registry.path(), &extra);
    assert_eq!(code, Some(0));
    assert_eq!(
        again["market"]["written"],
        json!({"rows": 0, "minute_rows": 0, "refused": []})
    );
    fs::remove_file(data.path().join("market/daily/NIFTY.parquet")).unwrap();
    let (code, lost, _) = register_with(archive.path(), registry.path(), &extra);
    assert_eq!(code, Some(0));
    assert_eq!(
        lost["market"]["written"],
        json!({"rows": 4, "minute_rows": 4 * 375, "refused": []})
    );
    assert_eq!(lost["market"]["files"][1]["rows"], 4);
}

#[test]
fn the_report_holds_the_catalogue_with_every_stock_the_archive_holds() {
    let archive = three_roots();
    let (registry, folder) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let rows = admin_rows(folder.path()).display().to_string();
    let (code, report, stderr) =
        register_with(archive.path(), registry.path(), &["--admin", &rows]);
    assert_eq!(code, Some(0), "{stderr}");
    assert!(report["market"].is_null());
    let catalogue = &report["catalogue"];
    let names: Vec<&str> = catalogue["underlyings"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|found| found["name"].as_str().unwrap())
        .collect();
    assert_eq!(
        names,
        [
            "BANKNIFTY",
            "INDIAVIX",
            "NIFTY",
            "SENSEX",
            "ABB",
            "M&M",
            "RELIANCE",
            "ZYDUSLIFE"
        ]
    );
    let stock = &catalogue["underlyings"][5];
    assert_eq!(
        (
            &stock["kind"],
            &stock["exchange"],
            &stock["instruments"][1]["days"]
        ),
        (&json!("stock"), &json!("NSE"), &json!(1))
    );
    let equity_codes: Vec<&str> = stock["instruments"][1]["reasons"]
        .as_array()
        .unwrap()
        .iter()
        .map(|reason| reason["code"].as_str().unwrap())
        .collect();
    assert_eq!(
        equity_codes,
        ["no_charge_rate", "no_charge_rate", "no_session"]
    );
}

#[test]
fn a_data_folder_without_admin_rows_or_an_unreadable_rows_file_is_a_usage_error() {
    let archive = three_roots();
    let registry = tempfile::tempdir().unwrap();
    let (code, report, stderr) = register_with(archive.path(), registry.path(), &["--data", "d"]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(report.is_null());
    assert!(
        stderr.contains("check register --data needs --admin"),
        "{stderr}"
    );
    let folder = tempfile::tempdir().unwrap();
    let bad = folder.path().join("rows.json");
    fs::write(&bad, "[]").unwrap();
    let bad = bad.display().to_string();
    let (code, report, stderr) = register_with(archive.path(), registry.path(), &["--admin", &bad]);
    assert_eq!(code, Some(2), "{stderr}");
    assert!(report.is_null());
    assert!(stderr.contains("is not an admin rows file"), "{stderr}");
    assert_eq!(fs::read_dir(registry.path()).unwrap().count(), 0);
}
