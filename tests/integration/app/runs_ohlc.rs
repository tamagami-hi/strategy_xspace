use crate::app::{Auth, Reply, START, TestApp};
use crate::builder::{ended, examples};
use crate::isolation::caller_of;
use crate::runs::{RUNS, builder_jobs, post_run, run_body};
use crate::strategy::create;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::backtest::record::{RUN_FILE, RunRecord};
use ssp_core::results::fills::{FILLS_FILE, Fill};
use ssp_core::results::json::read_json;
use ssp_core::results::table::read_table;
use std::path::{Path, PathBuf};
use time::macros::datetime;
use uuid::Uuid;

pub const WEDNESDAY: &str = "2026-07-29";
pub const THURSDAY: &str = "2026-07-30";
const WEDNESDAY_0920_15: i64 = datetime!(2026-07-29 09:20:15 +05:30).unix_timestamp() * 1000;

pub fn candle_week() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/RUN")
}

fn put(id: &str, action: &str, selection: &str) -> Value {
    json!({
        "id": id,
        "instrument": { "type": "option", "side": "PE" },
        "action": action,
        "lots": 1,
        "strike": { "type": "strike_type", "selection": selection },
        "risk": {
            "stop_loss": null, "target": null, "trailing": null, "timed_trailing": null,
            "lock_and_trail": null, "check_on": { "type": "ltp" }
        },
        "reentry": null,
        "momentum": null,
        "on_stop_loss": { "open_lazy": [] },
        "on_target": { "open_lazy": [] }
    })
}

pub fn put_credit() -> Value {
    json!({
        "schema_version": 1,
        "name": "NIFTY put credit on candles",
        "description": "Sell the ATM put and buy the fourth strike below at 09:20; stop at 50% of the premium; exit at 15:10.",
        "kind": "builder",
        "underlying": { "type": "index", "name": "NIFTY" },
        "session": { "start": "09:15:00", "end": "15:30:00" },
        "strategy_type": { "type": "intraday" },
        "capital": { "source": "run" },
        "selection_price": "ltp",
        "on_unresolved_leg": "skip_day",
        "parameters": {},
        "timing": {
            "entry": { "at": "09:20:00" },
            "exit_time": "15:10:00",
            "no_reentry_after": "15:00:00"
        },
        "filters": {
            "dte": null, "weekdays": null, "vix": null, "regimes": null, "excluded_dates": null
        },
        "legs": [put("pe_short", "sell", "ATM"), put("pe_hedge", "buy", "OTM4")],
        "lazy_legs": [],
        "leg_settings": { "square_off": "partial", "trail_to_breakeven": null },
        "overall_risk": {
            "stop_loss": { "type": "premium_pct", "value": 50 },
            "target": null, "trailing": null, "lock_and_trail": null,
            "daily_limits": null, "hybrid_stop_loss": null,
            "check_on": { "type": "ltp" }
        },
        "overall_reentry": null,
        "entry": { "type": "at_time" },
        "exit_conditions": [],
        "slippage": { "pct_of_premium": null }
    })
}

pub fn ohlc_body(strategy: Uuid, candles: Value) -> Value {
    let mut body = run_body(strategy, WEDNESDAY, THURSDAY);
    body["data_mode"] = json!("ohlc");
    body["bar_timeframe"] = json!("1m");
    body["fill_model"] = json!("next_bar_open");
    body["candles"] = candles;
    body
}

pub fn adverse() -> Value {
    json!({ "path": "adverse", "slippage_paise": 50 })
}

pub async fn candle_app(candles: Option<&Path>) -> TestApp {
    let archive = examples();
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.to_str()),
        ("SSP_CANDLES_DIR", candles.and_then(Path::to_str)),
    ];
    TestApp::start_at(START, &changes).await
}

pub async fn strategy_of(app: &TestApp, auth: &Auth, spec: Value) -> Uuid {
    let name = format!("put credit {}", Uuid::now_v7());
    let created = create(app, auth, &name, spec).await;
    assert_eq!(created.status, 201, "{}", created.text);
    created.body["id"].as_str().unwrap().parse().unwrap()
}

pub fn code(reply: &Reply) -> (u16, Option<&str>) {
    (reply.status, reply.body["error"]["code"].as_str())
}

#[tokio::test]
async fn an_ohlc_run_runs_over_the_candle_files_and_echoes_its_candles() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let strategy = strategy_of(&app, &ann, put_credit()).await;
    let posted = post_run(&app, &ann, ohlc_body(strategy, adverse())).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let read = app
        .call(Method::GET, &format!("{RUNS}/{run}"), &ann, None)
        .await;
    let stored = json!({ "path": "adverse", "slippage_paise": 50, "iv": null, "delta": "black76", "entry_iv": "own" });
    assert_eq!(read.body["candles"], stored, "{}", read.text);
    let fields = [
        "data_mode",
        "bar_timeframe",
        "fill_model",
        "fill_delay_seconds",
    ];
    let echoed: Vec<&Value> = fields.iter().map(|field| &read.body[field]).collect();
    assert_eq!(
        echoed,
        [
            &json!("ohlc"),
            &json!("1m"),
            &json!("next_bar_open"),
            &json!(0)
        ]
    );
    let folder = run_folder(app.data_path(), caller_of(&app, "ann").await.id, run);
    let record: RunRecord = read_json(&folder.join(RUN_FILE)).unwrap();
    let written = serde_json::to_value(&record).unwrap();
    assert_eq!(written["candles"], stored);
    assert_eq!(
        written["chain_expiries"].as_object().unwrap().len(),
        2,
        "{written}"
    );
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    let first: Vec<(i64, i64)> = fills
        .iter()
        .take(2)
        .map(|fill| (fill.ts, fill.fill_price))
        .collect();
    assert_eq!(fills.len(), 8);
    assert_eq!(
        first,
        [
            (WEDNESDAY_0920_15, 8_000 - 50),
            (WEDNESDAY_0920_15, 1_600 + 50)
        ]
    );
    let per_second = post_run(&app, &ann, run_body(strategy, "2026-10-26", "2026-10-28")).await;
    assert_eq!(per_second.status, 202, "{}", per_second.text);
    let other = per_second.body["run_id"].as_str().unwrap();
    let read = app
        .call(Method::GET, &format!("{RUNS}/{other}"), &ann, None)
        .await;
    assert_eq!(read.body["candles"], Value::Null, "{}", read.text);
    app.stop().await;
}

#[tokio::test]
async fn without_a_candle_root_an_ohlc_run_has_no_candle_data() {
    let app = candle_app(None).await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, put_credit()).await;
    let refused = post_run(&app, &admin, ohlc_body(strategy, adverse())).await;
    assert_eq!(
        code(&refused),
        (422, Some("unconfigured")),
        "{}",
        refused.text
    );
    assert_eq!(refused.body["error"]["message"], "no candle data");
    assert_eq!(builder_jobs(&app).await, 0);
    app.stop().await;
}

#[tokio::test]
async fn a_run_stored_with_colour_before_sim_33_runs_adverse_and_keeps_its_stored_path() {
    let archive = examples();
    let week = candle_week();
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.to_str()),
        ("SSP_CANDLES_DIR", week.to_str()),
    ];
    let app = TestApp::start_held(datetime!(2026-10-30 10:00 +05:30), &changes).await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, put_credit()).await;
    let posted = post_run(&app, &admin, ohlc_body(strategy, adverse())).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    let stored = json!({ "path": "colour", "slippage_paise": 50, "iv": null });
    sqlx::query("update runs set candles = $1 where id = $2")
        .bind(&stored)
        .bind(run)
        .execute(&app.pool)
        .await
        .unwrap();
    app.clock.advance(time::Duration::hours(6));
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let read = app
        .call(Method::GET, &format!("{RUNS}/{run}"), &admin, None)
        .await;
    assert_eq!(read.body["candles"], stored, "{}", read.text);
    let folder = run_folder(app.data_path(), caller_of(&app, "admin").await.id, run);
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    assert_eq!(fills.len(), 8);
    app.stop().await;
}
