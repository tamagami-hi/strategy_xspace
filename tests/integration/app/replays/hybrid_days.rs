use super::attached::post;
use super::{control, listen};
use crate::app::{Auth, TestApp};
use crate::builder::ended;
use crate::runs::post_run;
use crate::runs_hybrid_stock::{equity_from_0915, over_both_days, stock_app};
use crate::runs_ohlc::strategy_of;
use crate::store_jobs::settled;
use reqwest::Method;
use serde_json::{Value, json};
use time::macros::datetime;
use uuid::Uuid;

const CANDLE_DAY: &str = "2026-10-29";
const SECOND_DAY: &str = "2026-10-30";

fn fill_of(fill: &Value) -> Value {
    json!([
        fill["ts"],
        fill["leg"],
        fill["security_id"],
        fill["side"],
        fill["quantity"].as_i64().or(fill["qty"].as_i64()),
        fill["fill_price_paise"]
            .as_i64()
            .or(fill["price_paise"].as_i64()),
        fill["reason"],
    ])
}

async fn hybrid_run() -> (TestApp, Auth, Uuid, Uuid) {
    let app = stock_app().await;
    let admin = app.admin().await;
    settled(&app).await;
    sqlx::query(
        "insert into lot_sizes (underlying, instrument_kind, lot_size, first_expiry, source, \
         verified, note) values ('M&M', 'equity', 1, '2026-10-01', 'test', true, 'test')",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    let strategy = strategy_of(&app, &admin, equity_from_0915(json!({ "type": "equity" }))).await;
    let posted = post_run(&app, &admin, over_both_days(strategy)).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&app, run).await, ("done".to_string(), None));
    (app, admin, strategy, run)
}

async fn run_fills(app: &TestApp, auth: &Auth, run: Uuid, candle_day: bool) -> Vec<Value> {
    let path = format!("/api/v1/runs/{run}/fills?limit=500");
    let reply = app.call(Method::GET, &path, auth, None).await;
    let fills = reply.body["items"].as_array().unwrap();
    let second_day = datetime!(2026-10-30 00:00 +05:30).unix_timestamp() * 1000;
    fills
        .iter()
        .filter(|fill| (fill["ts"].as_i64().unwrap() < second_day) == candle_day)
        .map(fill_of)
        .collect()
}

async fn replayed(app: &TestApp, auth: &Auth, body: Value) -> (Vec<Value>, Value) {
    let reply = post(app, auth, body).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    let last = reply.body["grid"]["last_ts"].as_u64().unwrap();
    let heard = listen(app, auth, &id).await;
    let moved = control(app, auth, &id, json!({"action": "seek", "ts": last})).await;
    assert_eq!(moved.status, 200, "{}", moved.text);
    super::attached::wait_for(&heard, "end").await;
    let fills = heard.rows("fill", "fills").iter().map(fill_of).collect();
    heard.hang_up();
    (fills, reply.body["source"].clone())
}

fn strategy_body(strategy: Uuid, settings: Value) -> Value {
    let mut body = json!({
        "strategy_id": strategy, "strategy_version": 1, "capital_paise": 50_000_000,
    });
    for (key, value) in settings.as_object().unwrap() {
        body[key] = value.clone();
    }
    body
}

#[tokio::test]
async fn a_hybrid_stock_run_s_candle_day_replays_on_candles_as_the_run_walked_it() {
    let (app, admin, strategy, run) = hybrid_run().await;
    let wanted = run_fills(&app, &admin, run, true).await;
    assert_eq!(wanted.len(), 2, "{wanted:?}");
    let candles = json!({
        "fill_model": "next_bar_open", "fill_delay_seconds": 0, "bar_timeframe": "1m",
        "candles": { "path": "colour", "slippage_paise": 50 },
    });
    let body = json!({
        "date": CANDLE_DAY, "underlying": "M&M", "source": "candles",
        "strategy": strategy_body(strategy, candles),
    });
    let (fills, source) = replayed(&app, &admin, body).await;
    assert_eq!(source, "candles");
    assert_eq!(fills, wanted);
    app.stop().await;
}

#[tokio::test]
async fn a_hybrid_stock_run_s_archive_day_replays_per_second_by_the_run_s_fill_model() {
    let (app, admin, strategy, run) = hybrid_run().await;
    let wanted = run_fills(&app, &admin, run, false).await;
    assert!(!wanted.is_empty());
    let seconds = json!({ "fill_model": "next_touch" });
    let body = json!({
        "date": SECOND_DAY, "underlying": "M&M",
        "strategy": strategy_body(strategy, seconds),
    });
    let (fills, source) = replayed(&app, &admin, body).await;
    assert_eq!(source, Value::Null);
    assert_eq!(fills, wanted);
    app.stop().await;
}
