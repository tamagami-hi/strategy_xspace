use crate::check_run::{DUMP, Files, check_run_with};
use crate::db::TestDatabase;
use crate::runs_hybrid_stock::equity_from_0915;
use crate::runs_ohlc::{THURSDAY, WEDNESDAY, candle_week, put_credit};
use serde_json::{Value, json};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::table::read_table;
use std::path::Path;

async fn seeded_rows() -> Value {
    let (database, pool) = TestDatabase::migrated().await;
    let rows: Value = sqlx::query_scalar(DUMP).fetch_one(&pool).await.unwrap();
    database.drop(Some(pool)).await;
    rows
}

fn on_candles(files: &Files, rows: &Value, range: (&str, &str)) -> (Option<i32>, Value, String) {
    ran(files, rows, range, (&put_credit(), &candle_week()))
}

fn ran(
    files: &Files,
    rows: &Value,
    range: (&str, &str),
    (spec, root): (&Value, &Path),
) -> (Option<i32>, Value, String) {
    let admin = files.write("admin-rows.json", rows);
    let strategy = files.write("strategy.json", spec);
    let root = root.display().to_string();
    let flags = [
        "--candles",
        root.as_str(),
        "--path",
        "adverse",
        "--slippage-paise",
        "50",
    ];
    let out = files.out();
    check_run_with([&admin, &strategy, &out], range, None, &flags)
}

#[tokio::test]
async fn check_run_on_candles_runs_the_fixture_week_and_reports_its_peak_and_largest_day() {
    let rows = seeded_rows().await;
    let files = Files::new();
    let (code, report, stderr) = on_candles(&files, &rows, (WEDNESDAY, THURSDAY));
    assert_eq!(code, Some(0), "{stderr} {report}");
    let root = candle_week().display().to_string();
    let candles = json!({ "root": root, "path": "adverse", "slippage_paise": 50, "iv": null, "delta": "black76" });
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
async fn check_run_refuses_a_stock_by_name_since_it_reads_no_splits() {
    let mut rows = seeded_rows().await;
    let lots = rows["lot_sizes"].as_array_mut().unwrap();
    let mut lot = lots[0].clone();
    lot["underlying"] = json!("M&M");
    lot["instrument_kind"] = json!("stock_future");
    lot["first_expiry"] = json!("2027-03-30");
    lots.push(lot);
    let files = Files::new();
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/SIDS");
    let future = equity_from_0915(json!({ "type": "future", "slot": "current" }));
    let day = ("2026-10-29", "2026-10-29");
    let (code, report, stderr) = ran(&files, &rows, day, (&future, &fixtures));
    assert_eq!(code, Some(1), "{stderr}");
    let said = "check run does not take a stock strategy (M&M): it reads no table of splits, so lot sizes and prices from before one would be wrong";
    assert_eq!(report["refused"]["message"], said, "{report}");
    assert_eq!(report["refused"]["code"], "unsupported");
    assert!(!files.out().join("run").exists());
}
