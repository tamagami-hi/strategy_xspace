use crate::app::{Auth, TestApp};
use crate::builder::ended;
use crate::isolation::caller_of;
use crate::runs::post_run;
use crate::runs_ohlc::{
    WEDNESDAY, adverse, candle_app, candle_week, ohlc_body, put_credit, strategy_of,
};
use crate::runs_ohlc_sweeps::{on_candles, posted};
use crate::sweeps::{SWEEPS, grid_body};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::backtest::record::RUN_FILE;
use ssp_core::results::fills::{FILLS_FILE, Fill, FillReason};
use ssp_core::results::table::read_table;
use std::fs;
use std::path::Path;
use uuid::Uuid;

const OURS: [(u16, u32); 2] = [(0, 2_510_000), (1, 2_490_000)];
const THEIRS: [(u16, u32); 2] = [(0, 2_515_000), (1, 2_485_000)];

fn sold_by_delta(side: &str) -> Value {
    json!({
        "id": side.to_lowercase(),
        "instrument": { "type": "option", "side": side },
        "action": "sell",
        "lots": 1,
        "strike": { "type": "closest_delta", "target": 0.295 },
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

fn delta_sell() -> Value {
    let mut spec = put_credit();
    spec["legs"] = json!([sold_by_delta("CE"), sold_by_delta("PE")]);
    spec["overall_risk"] = Value::Null;
    spec["parameters"] = json!({
        "sl_pct": { "value": 30, "sweep": { "from": 10, "to": 30, "step": 10 } }
    });
    spec["legs"][0]["risk"]["stop_loss"] = json!({ "type": "pct", "value": { "param": "sl_pct" } });
    spec
}

async fn rated(app: &TestApp) {
    sqlx::query(
        "insert into risk_free_rates (effective_from, rate_ppb, entered_by, entered_at) \
         select '2026-01-01', 55000000, id, now() from users where role = 'admin' limit 1",
    )
    .execute(&app.pool)
    .await
    .unwrap();
}

fn decided(folder: &Path) -> (Vec<(u16, u32)>, Value) {
    let fills: Vec<Fill> = read_table(&folder.join(FILLS_FILE)).unwrap();
    let entries = fills
        .iter()
        .filter(|fill| fill.reason == FillReason::Entry)
        .map(|fill| (fill.leg, fill.key.strike_paise()))
        .collect();
    let record: Value = serde_json::from_slice(&fs::read(folder.join(RUN_FILE)).unwrap()).unwrap();
    (entries, record["candles"]["delta"].clone())
}

async fn spent(app: &TestApp, auth: &Auth, strategy: Uuid) -> Uuid {
    let lock = format!("/api/v1/strategies/{strategy}/holdout");
    let range = json!({ "from_date": WEDNESDAY, "to_date": WEDNESDAY });
    let locked = app.call(Method::POST, &lock, auth, Some(range)).await;
    assert_eq!(locked.status, 201, "{}", locked.text);
    let holdout = locked.body["holdout_id"].as_str().unwrap();
    let spend = json!({
        "strategy_version": 1, "name": "the last look", "data_mode": "ohlc",
        "bar_timeframe": "1m", "fill_model": "next_bar_open", "capital_paise": 50_000_000,
        "brokerage_plan_id": null, "include_untrusted_days": false, "candles": adverse(),
    });
    let path = format!("/api/v1/holdouts/{holdout}/spend");
    let reply = app.call(Method::POST, &path, auth, Some(spend)).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(app, run).await, ("done".to_string(), None));
    run
}

#[tokio::test]
async fn a_sweep_s_trials_and_a_holdout_spend_naming_no_delta_decide_on_black76() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let owner = caller_of(&app, "ann").await.id;
    rated(&app).await;
    let strategy = strategy_of(&app, &ann, delta_sell()).await;
    let body = on_candles(grid_body(strategy), WEDNESDAY, WEDNESDAY);
    let sweep = posted(&app, &ann, SWEEPS, body).await;
    let trials: Vec<Uuid> = sqlx::query_scalar("select id from runs where sweep_id = $1")
        .bind(sweep)
        .fetch_all(&app.pool)
        .await
        .unwrap();
    assert_eq!(trials.len(), 3);
    for trial in trials {
        let read = decided(&run_folder(app.data_path(), owner, trial));
        assert_eq!(read, (OURS.to_vec(), json!("black76")), "trial {trial}");
    }
    let spend = spent(&app, &ann, strategy).await;
    let read = decided(&run_folder(app.data_path(), owner, spend));
    assert_eq!(
        read,
        (OURS.to_vec(), json!("black76")),
        "the hold-out's spend"
    );
    let mut theirs = ohlc_body(strategy, adverse());
    theirs["candles"]["delta"] = json!("fyers");
    theirs["date_to"] = json!(WEDNESDAY);
    let reply = post_run(&app, &ann, theirs).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run: Uuid = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    let read = decided(&run_folder(app.data_path(), owner, run));
    assert_eq!(read, (THEIRS.to_vec(), Value::Null), "a run naming fyers");
    app.stop().await;
}
