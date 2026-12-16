use crate::app::{Auth, START, TestApp};
use crate::builder::{ended, examples};
use crate::isolation::caller_of;
use crate::runs::post_run;
use crate::runs_ohlc::{THURSDAY, adverse, candle_week, ohlc_body, put_credit, strategy_of};
use ssp_app::db::source_days;
use ssp_app::jobs::builder::run_folder;
use ssp_app::jobs::{market as job_market, market_scan};
use ssp_core::backtest::input::REFUSED_CANDLE_FILE;
use ssp_core::backtest::record::{RUN_FILE, RunRecord};
use ssp_core::results::json::read_json;
use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use uuid::Uuid;

const CHAIN: &str = "1MIN/CHAIN/NSE/NIFTY/2026/2026-07-30.bin.zst";
const SOURCE: &str = "OHLC/1MIN/CHAIN/NSE/NIFTY";

fn copy_tree(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        match path.is_dir() {
            true => copy_tree(&path, &target),
            false => {
                fs::copy(&path, &target).unwrap();
            }
        }
    }
}

fn week_with_a_refused_thursday() -> tempfile::TempDir {
    let copy = tempfile::tempdir().unwrap();
    copy_tree(&candle_week(), copy.path());
    fs::write(copy.path().join(CHAIN), b"not a zstd stream").unwrap();
    copy
}

async fn run_once(app: &TestApp, ann: &Auth, strategy: Uuid) -> RunRecord {
    let posted = post_run(app, ann, ohlc_body(strategy, adverse())).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(app, run).await, ("done".to_string(), None));
    let folder = run_folder(app.data_path(), caller_of(app, "ann").await.id, run);
    read_json(&folder.join(RUN_FILE)).unwrap()
}

async fn refused(app: &TestApp) -> Vec<(String, String)> {
    let records = source_days::refused_candles(&app.pool).await.unwrap();
    records
        .into_iter()
        .map(|record| (record.date.to_string(), record.source))
        .collect()
}

#[tokio::test]
async fn a_refused_candle_file_leaves_its_day_out_is_recorded_once_and_forgotten_once_replaced() {
    let week = week_with_a_refused_thursday();
    let archive = examples();
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.to_str()),
        ("SSP_CANDLES_DIR", week.path().to_str()),
    ];
    let app = TestApp::start_at(START, &changes).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let strategy = strategy_of(&app, &ann, put_credit()).await;
    let record = run_once(&app, &ann, strategy).await;
    let thursday: Vec<_> = record
        .left_out
        .iter()
        .filter(|out| out.date.to_string() == THURSDAY)
        .collect();
    assert_eq!(thursday.len(), 1, "{:?}", record.left_out);
    assert_eq!(thursday[0].status, REFUSED_CANDLE_FILE);
    assert!(
        thursday[0]
            .detail
            .starts_with(&format!("{CHAIN} is refused: ")),
        "{}",
        thursday[0].detail
    );
    let once = vec![(THURSDAY.to_string(), SOURCE.to_string())];
    assert_eq!(refused(&app).await, once);
    run_once(&app, &ann, strategy).await;
    assert_eq!(refused(&app).await, once);
    fs::copy(candle_week().join(CHAIN), week.path().join(CHAIN)).unwrap();
    let data = tempfile::tempdir().unwrap();
    let inputs = job_market::MarketInputs {
        data: data.path().to_path_buf(),
        sessions: Vec::new(),
        rates: Vec::new(),
        again: None,
    };
    let stop = Arc::new(AtomicBool::new(false));
    market_scan::scan(&app.pool, &archive, Some(week.path()), &inputs, &stop)
        .await
        .unwrap();
    assert_eq!(refused(&app).await, Vec::new());
    app.stop().await;
}
