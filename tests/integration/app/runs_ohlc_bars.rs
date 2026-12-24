use crate::app::Auth;
use crate::builder::{copied, ended};
use crate::isolation::caller_of;
use crate::runs::post_run;
use crate::runs_ohlc::{
    adverse, candle_app, candle_week, code, ohlc_body, put_credit, strategy_of,
};
use crate::runs_ohlc_sweeps::{on_candles, posted, swept};
use crate::sweeps::SWEEPS;
use crate::walk_forward;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::results::daily::{DAILY_FILE, DailyRow};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::table::read_table;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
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
    let mut body = ohlc_body(strategy, adverse());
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

fn own_folder_and_minutes() -> TempDir {
    let root = tempfile::tempdir().unwrap();
    for held in [bar_days(), candle_week()] {
        copied(&held, root.path());
    }
    root
}

#[tokio::test]
async fn a_five_minute_walk_forward_is_cut_from_the_days_its_runs_walk() {
    let root = own_folder_and_minutes();
    let app = candle_app(Some(root.path())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let strategy = strategy_of(&app, &ann, swept()).await;
    let five = |body: Value| {
        let mut body = on_candles(body, "2026-07-24", "2026-07-30");
        body["bar_timeframe"] = json!("5m");
        body
    };
    let posted_run = post_run(&app, &ann, five(ohlc_body(strategy, adverse()))).await;
    assert_eq!(posted_run.status, 202, "{}", posted_run.text);
    let run: Uuid = posted_run.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let folder = run_folder(app.data_path(), caller_of(&app, "ann").await.id, run);
    let days: Vec<DailyRow> = read_table(&folder.join(DAILY_FILE)).unwrap();
    let walked: Vec<String> = days.iter().map(|day| day.date.to_string()).collect();
    assert_eq!(walked.len(), 5, "{walked:?}");
    let path = format!("{SWEEPS}/walk-forward");
    let sweep = posted(&app, &ann, &path, five(walk_forward::body(strategy))).await;
    let windows: Vec<(String, String, bool)> = sqlx::query_as(
        "select distinct date_from::text, date_to::text, is_oos from runs \
         where sweep_id = $1 order by is_oos, date_from",
    )
    .bind(sweep)
    .fetch_all(&app.pool)
    .await
    .unwrap();
    let one_day = |oos: bool| {
        let own = windows.iter().filter(move |window| window.2 == oos);
        own.map(|window| {
            assert_eq!(window.0, window.1);
            window.0.clone()
        })
        .collect::<Vec<String>>()
    };
    assert_eq!(one_day(false), walked[..4]);
    assert_eq!(one_day(true), walked[1..]);
    app.stop().await;
}

async fn one_minute_only(app: &crate::app::TestApp, auth: &Auth, strategy: Uuid) -> Value {
    let path = format!("/api/v1/strategies/{strategy}/versions/1");
    let read = app.call(Method::GET, &path, auth, None).await;
    assert_eq!(read.status, 200, "{}", read.text);
    read.body["one_minute_only"].clone()
}

#[tokio::test]
async fn a_version_that_counts_minutes_names_why_its_run_takes_1m_alone() {
    let app = candle_app(Some(&bar_days())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let mut spiked = put_credit();
    spiked["timing"]["entry"] = json!({ "between": ["09:20:00", "15:00:00"] });
    let condition = "spike(\"spot\", 5m, 2, 5m).up >= 1";
    spiked["entry"] = json!({ "type": "condition", "expr": condition, "max_entries": 1 });
    let spiked = strategy_of(&app, &ann, spiked).await;
    let plain = strategy_of(&app, &ann, put_credit()).await;
    let reason = "spike() counts one-minute candles";
    assert_eq!(one_minute_only(&app, &ann, spiked).await, json!(reason));
    assert_eq!(one_minute_only(&app, &ann, plain).await, Value::Null);
    let mut body = ohlc_body(spiked, adverse());
    body["bar_timeframe"] = json!("5m");
    let refused = post_run(&app, &ann, body).await;
    assert_eq!(
        code(&refused),
        (422, Some("unconfigured")),
        "{}",
        refused.text
    );
    let words = format!("{reason}, which a 5m ohlc run does not walk");
    assert_eq!(refused.body["error"]["message"], json!(words));
    app.stop().await;
}
