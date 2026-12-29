use crate::app::{Auth, TestApp};
use crate::builder::ended;
use crate::isolation::caller_of;
use crate::runs::post_run;
use crate::runs_ohlc::{
    THURSDAY, WEDNESDAY, adverse, candle_app, candle_week, ohlc_body, put_credit, strategy_of,
};
use crate::sweeps::{SWEEPS, grid_body};
use crate::walk_forward;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_app::jobs::market_read::{ATTRIBUTION, folder_name};
use ssp_core::backtest::record::{ANALYSIS_DIR, BASE_VIEW, RUN_FILE};
use ssp_core::results::daily::DAILY_FILE;
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::table::read_table;
use ssp_core::results::trades::TRADES_FILE;
use ssp_core::results::view::VIEW_DIR;
use std::fs;
use std::path::Path;
use std::time::Duration as Wait;
use uuid::Uuid;

const MONDAY: &str = "2026-07-27";
const STORED: &str = r#"{"iv": null, "delta": "black76", "path": "adverse", "entry_iv": "own", "slippage_paise": 50}"#;

fn stored() -> Value {
    serde_json::from_str(STORED).unwrap()
}

pub(crate) fn swept() -> Value {
    let mut spec = put_credit();
    spec["parameters"] = json!({
        "sl_pct": { "value": 30, "sweep": { "from": 10, "to": 30, "step": 10 } }
    });
    spec["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": { "param": "sl_pct" } });
    spec
}

pub(crate) fn on_candles(mut body: Value, from: &str, to: &str) -> Value {
    body["date_from"] = json!(from);
    body["date_to"] = json!(to);
    body["data_mode"] = json!("ohlc");
    body["bar_timeframe"] = json!("1m");
    body["fill_model"] = json!("next_bar_open");
    body["candles"] = adverse();
    body
}

async fn sweep_done(app: &TestApp, id: Uuid) {
    let status = || async {
        let status: String = sqlx::query_scalar("select status from sweeps where id = $1")
            .bind(id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        status
    };
    tokio::time::timeout(Wait::from_secs(120), async {
        while !["done", "failed"].contains(&status().await.as_str()) {
            tokio::time::sleep(Wait::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(status().await, "done");
}

pub(crate) async fn posted(app: &TestApp, auth: &Auth, path: &str, body: Value) -> Uuid {
    let reply = app.call(Method::POST, path, auth, Some(body)).await;
    assert_eq!(reply.status, 202, "{path}: {}", reply.text);
    let id = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    sweep_done(app, id).await;
    id
}

async fn single(app: &TestApp, auth: &Auth, strategy: Uuid, from: &str, to: &str) -> Uuid {
    let body = on_candles(ohlc_body(strategy, adverse()), from, to);
    let reply = post_run(app, auth, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(app, run).await, ("done".to_string(), None));
    run
}

fn files_under(folder: &Path, under: &str, found: &mut Vec<String>) {
    for entry in fs::read_dir(folder.join(under)).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name().to_string_lossy().into_owned();
        let relative = match under {
            "" => name,
            _ => format!("{under}/{name}"),
        };
        if entry.path().is_dir() {
            files_under(folder, &relative, found);
        } else {
            found.push(relative);
        }
    }
}

pub(crate) fn bytes_of(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    files_under(folder, "", &mut found);
    let read_after = folder_name(&format!("{ANALYSIS_DIR}/{BASE_VIEW}"), ATTRIBUTION);
    found.retain(|file| !file.starts_with(&read_after));
    found.sort();
    let read = |file: String| {
        let bytes = fs::read(folder.join(&file)).unwrap();
        (file, bytes)
    };
    found.into_iter().map(read).collect()
}

pub(crate) fn same_trades(trial: &Path, alone: &Path) {
    let base = format!("{ANALYSIS_DIR}/{BASE_VIEW}/{VIEW_DIR}");
    for file in [
        FILLS_FILE.to_string(),
        TRADES_FILE.to_string(),
        DAILY_FILE.to_string(),
        format!("{base}/{DAILY_FILE}"),
        format!("{base}/{TRADES_FILE}"),
    ] {
        let read = |folder: &Path| fs::read(folder.join(&file)).unwrap();
        assert_eq!(read(trial), read(alone), "{file}");
    }
}

pub(crate) async fn trial_at(app: &TestApp, sweep: Uuid, window: Option<i32>, pct: i64) -> Uuid {
    sqlx::query_scalar(
        "select id from runs where sweep_id = $1 and (parameters->>'sl_pct')::int = $2 \
         and window_index is not distinct from $3 and is_oos is not true",
    )
    .bind(sweep)
    .bind(pct)
    .bind(window)
    .fetch_one(&app.pool)
    .await
    .unwrap()
}

async fn ohlc_family(app: &TestApp, strategy: Uuid) -> Vec<(String, String, String, i64)> {
    sqlx::query_as(
        "select from_date::text, to_date::text, data_mode, trials_total \
         from family_trial_counts where strategy_id = $1 order by from_date, to_date",
    )
    .bind(strategy)
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn an_ohlc_sweeps_trial_writes_byte_for_byte_the_single_ohlc_run_of_its_value() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let owner = caller_of(&app, "ann").await.id;
    let strategy = strategy_of(&app, &ann, swept()).await;
    let alone = single(&app, &ann, strategy, WEDNESDAY, THURSDAY).await;
    let body = on_candles(grid_body(strategy), WEDNESDAY, THURSDAY);
    let sweep = posted(&app, &ann, SWEEPS, body).await;
    let stored_candles: Vec<Option<Value>> =
        sqlx::query_scalar("select candles from runs where sweep_id = $1 order by trial_index")
            .bind(sweep)
            .fetch_all(&app.pool)
            .await
            .unwrap();
    assert_eq!(stored_candles, vec![Some(stored()); 3]);
    let run_fields: Value = sqlx::query_scalar("select run_fields from sweeps where id = $1")
        .bind(sweep)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(run_fields["candles"], stored(), "{run_fields}");
    let trial = trial_at(&app, sweep, None, 30).await;
    let trial = run_folder(app.data_path(), owner, trial);
    let alone = run_folder(app.data_path(), owner, alone);
    let written = bytes_of(&trial);
    assert!(
        written.iter().any(|(file, _)| file == RUN_FILE),
        "{trial:?}"
    );
    assert_eq!(written, bytes_of(&alone));
    let ledger: i64 = sqlx::query_scalar(
        "select count(*) from trial_ledger where sweep_id = $1 and source = 'sweep_trial' \
         and data_mode = 'ohlc'",
    )
    .bind(sweep)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(ledger, 3);
    let family = ohlc_family(&app, strategy).await;
    let expected = (
        WEDNESDAY.to_string(),
        THURSDAY.to_string(),
        "ohlc".to_string(),
        4,
    );
    assert_eq!(
        family,
        [expected],
        "the run and three trials over one range"
    );
    app.stop().await;
}

#[tokio::test]
async fn an_ohlc_sweeps_trial_reads_its_equity_and_events_as_its_single_run_does() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let strategy = strategy_of(&app, &ann, swept()).await;
    let alone = single(&app, &ann, strategy, WEDNESDAY, THURSDAY).await;
    let body = on_candles(grid_body(strategy), WEDNESDAY, THURSDAY);
    let sweep = posted(&app, &ann, SWEEPS, body).await;
    let trial = trial_at(&app, sweep, None, 30).await;
    for route in ["equity?adjustment=base", "events"] {
        let mut bodies = Vec::new();
        for run in [trial, alone] {
            let path = format!("/api/v1/runs/{run}/{route}");
            let reply = app.call(Method::GET, &path, &ann, None).await;
            assert_eq!(reply.status, 200, "{route}: {}", reply.text);
            bodies.push(reply.body);
        }
        assert_eq!(bodies[0], bodies[1], "{route}");
    }
    let path = format!("/api/v1/runs/{trial}/equity?adjustment=base");
    let equity = app.call(Method::GET, &path, &ann, None).await;
    assert_eq!(equity.body["resolution"], "downsampled", "{}", equity.text);
    app.stop().await;
}

#[tokio::test]
async fn a_walk_forward_window_on_candles_equals_the_single_ohlc_run_over_that_window() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let owner = caller_of(&app, "ann").await.id;
    let strategy = strategy_of(&app, &ann, swept()).await;
    let body = on_candles(walk_forward::body(strategy), MONDAY, THURSDAY);
    let path = format!("{SWEEPS}/walk-forward");
    let sweep = posted(&app, &ann, &path, body).await;
    let windows: Vec<(i32, String, String, bool, Value)> = sqlx::query_as(
        "select window_index, date_from::text, date_to::text, is_oos, metrics from runs \
         where sweep_id = $1 order by trial_index",
    )
    .bind(sweep)
    .fetch_all(&app.pool)
    .await
    .unwrap();
    let days: Vec<(&str, &str)> = windows
        .iter()
        .filter(|row| row.3)
        .map(|row| (row.1.as_str(), row.2.as_str()))
        .collect();
    assert_eq!(
        days,
        [
            ("2026-07-28", "2026-07-28"),
            ("2026-07-29", "2026-07-29"),
            ("2026-07-30", "2026-07-30")
        ]
    );
    for row in windows.iter().filter(|row| row.3) {
        assert_eq!(row.4["trades_dropped"], 0, "window {}", row.0);
    }
    let first = &windows[0];
    let trial = trial_at(&app, sweep, Some(first.0), 30).await;
    let alone = single(&app, &ann, strategy, &first.1, &first.2).await;
    let pool = &app.pool;
    let net = |run: Uuid| async move {
        let metrics: Value = sqlx::query_scalar("select metrics from runs where id = $1")
            .bind(run)
            .fetch_one(pool)
            .await
            .unwrap();
        metrics["net_pnl"].clone()
    };
    assert_eq!(net(trial).await, net(alone).await);
    same_trades(
        &run_folder(app.data_path(), owner, trial),
        &run_folder(app.data_path(), owner, alone),
    );
    app.stop().await;
}

#[tokio::test]
async fn a_holdout_spend_on_candles_reads_candles_and_is_charged_to_the_holdout() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let owner = caller_of(&app, "ann").await.id;
    let strategy = strategy_of(&app, &ann, put_credit()).await;
    let lock = format!("/api/v1/strategies/{strategy}/holdout");
    let range = json!({ "from_date": WEDNESDAY, "to_date": THURSDAY });
    let locked = app.call(Method::POST, &lock, &ann, Some(range)).await;
    assert_eq!(locked.status, 201, "{}", locked.text);
    let holdout = locked.body["holdout_id"].as_str().unwrap();
    let spend = json!({
        "strategy_version": 1, "name": "the last look", "data_mode": "ohlc",
        "bar_timeframe": "1m", "fill_model": "next_bar_open", "capital_paise": 50_000_000,
        "brokerage_plan_id": null, "include_untrusted_days": false, "candles": adverse(),
    });
    let path = format!("/api/v1/holdouts/{holdout}/spend");
    let reply = app
        .call(Method::POST, &path, &ann, Some(spend.clone()))
        .await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run: Uuid = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let read = app.call(Method::GET, &lock, &ann, None).await;
    assert_eq!(read.body["spent_run_id"], json!(run), "{}", read.text);
    assert!(read.body["spent_ts"].is_i64(), "{}", read.text);
    let shown = app
        .call(Method::GET, &format!("/api/v1/runs/{run}"), &ann, None)
        .await;
    assert_eq!(shown.body["holdout_spent"], true, "{}", shown.text);
    assert_eq!(shown.body["candles"], stored(), "{}", shown.text);
    let folder = run_folder(app.data_path(), owner, run);
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    assert_eq!(fills.len(), 8);
    let ledger: Vec<(String, String)> =
        sqlx::query_as("select source, data_mode from trial_ledger where run_id = $1")
            .bind(run)
            .fetch_all(&app.pool)
            .await
            .unwrap();
    assert_eq!(ledger, [("run".to_string(), "ohlc".to_string())]);
    let again = app.call(Method::POST, &path, &ann, Some(spend)).await;
    assert_eq!(again.status, 409, "{}", again.text);
    app.stop().await;
}

#[tokio::test]
async fn a_per_second_sweep_beside_candles_stores_no_candles_on_its_trials() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, swept()).await;
    let reply = app
        .call(Method::POST, SWEEPS, &admin, Some(grid_body(strategy)))
        .await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let sweep: Uuid = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    let rows: Vec<(String, Option<Value>)> =
        sqlx::query_as("select data_mode, candles from runs where sweep_id = $1")
            .bind(sweep)
            .fetch_all(&app.pool)
            .await
            .unwrap();
    assert_eq!(rows, vec![("per_second".to_string(), None); 3]);
    let run_fields: Value = sqlx::query_scalar("select run_fields from sweeps where id = $1")
        .bind(sweep)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(run_fields["candles"], Value::Null, "{run_fields}");
    app.stop().await;
}
