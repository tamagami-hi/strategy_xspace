use crate::check_run::{DUMP, Files, check_run_with};
use crate::db::TestDatabase;
use crate::runs_ohlc::{THURSDAY, WEDNESDAY, candle_week, put_credit};
use serde_json::{Value, json};
use ssp_core::registry::candles::register_candles;
use ssp_core::registry::writer::RegistryWriter;
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::table::read_table;

async fn seeded_rows() -> Value {
    let (database, pool) = TestDatabase::migrated().await;
    let rows: Value = sqlx::query_scalar(DUMP).fetch_one(&pool).await.unwrap();
    database.drop(Some(pool)).await;
    rows
}

fn on_candles(files: &Files, rows: &Value, range: (&str, &str)) -> (Option<i32>, Value, String) {
    on_candles_with(files, rows, range, true)
}

fn on_candles_with(
    files: &Files,
    rows: &Value,
    range: (&str, &str),
    registered: bool,
) -> (Option<i32>, Value, String) {
    let admin = files.write("admin-rows.json", rows);
    let strategy = files.write("put-credit.json", &put_credit());
    let registry = files.out().join("registry");
    std::fs::create_dir_all(&registry).unwrap();
    if registered {
        let mut writer = RegistryWriter::open(&registry).unwrap();
        register_candles(&candle_week(), &mut writer).unwrap();
    }
    let root = candle_week().display().to_string();
    let flags = [
        "--candles",
        root.as_str(),
        "--path",
        "adverse",
        "--slippage-paise",
        "50",
    ];
    let out = files.out();
    check_run_with([&registry, &admin, &strategy, &out], range, None, &flags)
}

#[tokio::test]
async fn check_run_on_candles_runs_the_fixture_week_and_reports_its_peak_and_largest_day() {
    let rows = seeded_rows().await;
    let files = Files::new();
    let (code, report, stderr) = on_candles(&files, &rows, (WEDNESDAY, THURSDAY));
    assert_eq!(code, Some(0), "{stderr} {report}");
    let root = candle_week().display().to_string();
    let candles = json!({ "root": root, "path": "adverse", "slippage_paise": 50, "iv": null });
    assert_eq!(report["candles"], candles);
    assert_eq!(report["underlying"], "NIFTY");
    assert_eq!(
        (&report["days_total"], &report["days_traded"]),
        (&json!(2), &json!(2))
    );
    let largest = &report["largest_day"];
    let date = largest["date"].as_str().unwrap();
    assert!([WEDNESDAY, THURSDAY].contains(&date), "{largest}");
    let bytes = largest["bytes"].as_u64().unwrap();
    assert!(bytes > 0 && bytes < report["day_budget_bytes"].as_u64().unwrap());
    assert!(report["peak_rss_kib"].as_u64().unwrap() * 1024 > bytes);
    assert!(report["base"]["metrics"].is_object());
    let fills: Vec<Fill> = read_table(&files.out().join("run").join(FILLS_FILE)).unwrap();
    assert_eq!(fills.len(), 8);
}

#[tokio::test]
async fn check_run_on_candles_refuses_a_range_with_no_chain_day() {
    let rows = seeded_rows().await;
    let files = Files::new();
    let (code, report, stderr) = on_candles(&files, &rows, ("2026-08-03", "2026-08-04"));
    assert_eq!(code, Some(1), "{stderr}");
    assert_eq!(report["refused"]["code"], "not_backtestable");
    assert_eq!(report["refused"]["reasons"][0]["code"], "no_days");
    assert!(!files.out().join("run").exists());
}

#[tokio::test]
async fn check_run_on_candles_leaves_out_days_the_registry_has_no_ids_for() {
    let rows = seeded_rows().await;
    let files = Files::new();
    let (code, report, stderr) = on_candles_with(&files, &rows, (WEDNESDAY, THURSDAY), false);
    assert_eq!(code, Some(0), "{stderr} {report}");
    assert_eq!(report["days_traded"], json!(0), "{report}");
    let details: Vec<&str> = report["left_out"]
        .as_array()
        .unwrap()
        .iter()
        .map(|left| left["detail"].as_str().unwrap())
        .collect();
    assert_eq!(details.len(), 2, "{report}");
    assert!(
        details.iter().all(|detail| detail.contains("(SID-7)")),
        "{report}"
    );
}
