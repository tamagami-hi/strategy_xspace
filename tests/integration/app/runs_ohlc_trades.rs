use crate::app::{Auth, TestApp};
use crate::builder::ended;
use crate::runs::{RUNS, post_run, run_body};
use crate::runs_ohlc::{adverse, candle_app, candle_week, ohlc_body, put_credit, strategy_of};
use reqwest::Method;
use serde_json::{Value, json};
use time::macros::datetime;
use uuid::Uuid;

const WEDNESDAY_0920: i64 = datetime!(2026-07-29 09:20:00 +05:30).unix_timestamp() * 1000;
const WEDNESDAY_1000: i64 = datetime!(2026-07-29 10:00:00 +05:30).unix_timestamp() * 1000;

async fn done_run(app: &TestApp, auth: &Auth, body: Value) -> Uuid {
    let posted = post_run(app, auth, body).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(app, run).await, ("done".to_string(), None));
    run
}

async fn trades_of(app: &TestApp, auth: &Auth, run: Uuid) -> Vec<Value> {
    let path = format!("{RUNS}/{run}/trades?adjustment=base&limit=500");
    let read = app.call(Method::GET, &path, auth, None).await;
    assert_eq!(read.status, 200, "{}", read.text);
    read.body["items"].as_array().unwrap().clone()
}

#[tokio::test]
async fn a_candle_runs_trade_gives_its_entry_and_exit_candle_and_a_per_second_trade_none() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, put_credit()).await;
    let run = done_run(&app, &admin, ohlc_body(strategy, adverse())).await;
    let trades = trades_of(&app, &admin, run).await;
    let short = trades
        .iter()
        .find(|trade| trade["leg"] == 0 && trade["entry_date"] == "2026-07-29")
        .unwrap();
    let mut exit = short["exit_candle"].clone();
    let between = exit.as_object_mut().and_then(|exit| exit.remove("between"));
    let between = between.unwrap_or_default();
    let beyond = exit
        .as_object_mut()
        .and_then(|exit| exit.remove("beyond_fill_paise"));
    let exit_price = short["exit_price_paise"].as_i64().unwrap_or_default();
    assert_eq!(short["exit_reason"], "overall_sl", "{short}");
    assert_eq!(beyond, Some(json!(32_950 - exit_price)), "{short}");
    assert!(exit_price < 32_950 - 10_000, "{short}");
    assert_eq!(
        (between["from"].as_str(), exit_price),
        (Some("open"), 10_500),
        "{short}"
    );
    let fraction = between["fraction"].as_f64().unwrap_or(-1.0);
    assert!((fraction - 3_450.0 / 25_950.0).abs() < 1e-3, "{short}");
    assert_eq!(
        (&short["entry_candle"], &exit),
        (
            &json!({
                "minute_start": WEDNESDAY_0920,
                "open": 8_000, "high": 8_050, "low": 7_970, "close": 7_980,
                "frame": "next_open", "point": "open"
            }),
            &json!({
                "minute_start": WEDNESDAY_1000,
                "open": 7_000, "high": 32_950, "low": 6_990, "close": 32_900,
                "frame": "extreme_1", "point": "high"
            })
        ),
        "{short}"
    );
    let per_second = done_run(&app, &admin, run_body(strategy, "2026-10-26", "2026-10-28")).await;
    let trades = trades_of(&app, &admin, per_second).await;
    assert!(!trades.is_empty());
    assert!(
        trades
            .iter()
            .all(|trade| trade.get("entry_candle").is_none() && trade.get("exit_candle").is_none())
    );
    app.stop().await;
}

#[tokio::test]
async fn only_a_candle_runs_stop_exit_says_how_far_its_bar_went_past_the_fill() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, put_credit()).await;
    let run = done_run(&app, &admin, ohlc_body(strategy, adverse())).await;
    let trades = trades_of(&app, &admin, run).await;
    let stops = ["stop_loss", "trail", "overall_sl"];
    let (stopped, others): (Vec<&Value>, Vec<&Value>) = trades
        .iter()
        .filter(|trade| trade["exit_candle"].is_object())
        .partition(|trade| stops.contains(&trade["exit_reason"].as_str().unwrap_or_default()));
    assert!(!stopped.is_empty() && !others.is_empty());
    assert!(
        stopped
            .iter()
            .all(|trade| trade["exit_candle"]["beyond_fill_paise"].is_i64())
    );
    assert!(
        others
            .iter()
            .all(|trade| trade["exit_candle"].get("beyond_fill_paise").is_none())
    );
    assert!(
        trades
            .iter()
            .all(|trade| trade["entry_candle"].get("beyond_fill_paise").is_none())
    );
    app.stop().await;
}

#[tokio::test]
async fn a_candle_sale_floored_at_5_paise_says_so_on_its_trades_exit_candle() {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, put_credit()).await;
    let costly = json!({ "path": "adverse", "slippage_paise": 2_000 });
    let run = done_run(&app, &admin, ohlc_body(strategy, costly)).await;
    let trades = trades_of(&app, &admin, run).await;
    let floored = |end: &str| -> Vec<(Value, Value)> {
        let marked = trades.iter().filter(|trade| trade[end]["floored"] == true);
        marked
            .map(|trade| (trade["leg"].clone(), trade["entry_date"].clone()))
            .collect()
    };
    let hedge = |date: &str| (json!(1), json!(date));
    assert_eq!(
        floored("exit_candle"),
        [hedge("2026-07-29"), hedge("2026-07-30")]
    );
    assert_eq!(floored("entry_candle"), []);
    app.stop().await;
}
