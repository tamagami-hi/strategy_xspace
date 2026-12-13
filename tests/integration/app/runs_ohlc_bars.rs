use crate::builder::ended;
use crate::isolation::caller_of;
use crate::runs::post_run;
use crate::runs_ohlc::{candle_app, colour, ohlc_body, put_credit, strategy_of};
use serde_json::json;
use ssp_app::jobs::builder::run_folder;
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::table::read_table;
use std::path::{Path, PathBuf};
use time::macros::datetime;
use uuid::Uuid;

const FRIDAY_0921_15: i64 = datetime!(2026-07-24 09:21:15 +05:30).unix_timestamp() * 1000;
const MONDAY_0921_15: i64 = datetime!(2026-07-27 09:21:15 +05:30).unix_timestamp() * 1000;

fn bar_days() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/RUN_5M")
}

#[tokio::test]
async fn a_five_minute_run_reads_the_5min_folder_and_builds_a_minute_only_days_bars() {
    let app = candle_app(Some(&bar_days())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let strategy = strategy_of(&app, &ann, put_credit()).await;
    let mut body = ohlc_body(strategy, colour());
    body["bar_timeframe"] = json!("5m");
    body["date_from"] = json!("2026-07-24");
    body["date_to"] = json!("2026-07-27");
    let posted = post_run(&app, &ann, body.clone()).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let folder = run_folder(app.data_path(), caller_of(&app, "ann").await.id, run);
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    let entries: Vec<(i64, i64)> = fills
        .iter()
        .take(2)
        .map(|fill| (fill.ts, fill.fill_price))
        .collect();
    assert_eq!(fills.len(), 8);
    assert_eq!(
        entries,
        [(FRIDAY_0921_15, 8_000 - 50), (FRIDAY_0921_15, 1_600 + 50)]
    );
    body["date_from"] = json!("2026-07-27");
    let built = post_run(&app, &ann, body).await;
    assert_eq!(built.status, 202, "{}", built.text);
    let run: Uuid = built.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let folder = run_folder(app.data_path(), caller_of(&app, "ann").await.id, run);
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    assert_eq!(fills.len(), 4);
    assert!(fills.iter().take(2).all(|fill| fill.ts == MONDAY_0921_15));
    app.stop().await;
}
