use super::attached::{post, wait_for};
use super::{control, listen, scans_seen};
use crate::app::{Auth, TestApp};
use crate::builder::ended;
use crate::isolation::caller_of;
use crate::runs::post_run;
use crate::runs_ohlc::{
    WEDNESDAY, adverse, candle_app, candle_week, ohlc_body, put_credit, strategy_of,
};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::results::events::{EVENTS_FILE, Event};
use ssp_core::results::json::read_json;
use ssp_core::results::table::read_table;
use uuid::Uuid;

fn fill_of(fill: &Value) -> Value {
    json!([
        fill["ts"],
        fill["leg"],
        fill["key"],
        fill["side"],
        fill["quantity"].as_i64().or(fill["qty"].as_i64()),
        fill["fill_price_paise"]
            .as_i64()
            .or(fill["price_paise"].as_i64()),
        fill["reason"],
    ])
}

fn on_candles(strategy: Uuid, candles: Value) -> Value {
    json!({
        "date": WEDNESDAY, "underlying": "NIFTY", "source": "candles",
        "strategy": {
            "strategy_id": strategy, "strategy_version": 1,
            "fill_model": "next_bar_open", "capital_paise": 50_000_000,
            "bar_timeframe": "1m", "candles": candles,
        },
    })
}

fn with_iv() -> Value {
    let mut candles = adverse();
    candles["iv"] = Value::Null;
    candles
}

fn event_of(event: &Event) -> Value {
    json!([
        event.ts,
        event.kind,
        event.leg,
        event.key.map(|key| key.to_string()),
        event.detail
    ])
}

fn heard_event(event: &Value) -> Value {
    json!([
        event["ts"],
        event["kind"],
        event["leg"],
        event["key"],
        event["detail"]
    ])
}

type DayRun = (Vec<Value>, Value, Vec<Value>);

async fn day_run(app: &TestApp, auth: &Auth, strategy: Uuid) -> DayRun {
    let mut body = ohlc_body(strategy, with_iv());
    body["date_to"] = json!(WEDNESDAY);
    let posted = post_run(app, auth, body).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(app, run).await, ("done".to_string(), None));
    let path = format!("/api/v1/runs/{run}/fills?limit=500");
    let reply = app.call(Method::GET, &path, auth, None).await;
    let fills = reply.body["items"]
        .as_array()
        .unwrap_or_else(|| panic!("{}", reply.text));
    let owner = caller_of(app, "ann").await.id;
    let folder = run_folder(app.data_path(), owner, run);
    let metrics: Value = read_json(&folder.join("metrics.json")).unwrap();
    let events: Vec<Event> = read_table(&folder.join(EVENTS_FILE)).unwrap();
    let events = events.iter().map(event_of).collect();
    (fills.iter().map(fill_of).collect(), metrics, events)
}

async fn ready() -> (TestApp, Auth, Uuid) {
    ready_with(put_credit()).await
}

async fn ready_with(spec: Value) -> (TestApp, Auth, Uuid) {
    let app = candle_app(Some(&candle_week())).await;
    scans_seen(&app).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let strategy = strategy_of(&app, &ann, spec).await;
    (app, ann, strategy)
}

#[tokio::test]
async fn a_candle_day_s_replay_gives_its_minutes_run_s_fills_and_every_figure() {
    replays_as_its_run(put_credit()).await;
}

#[tokio::test]
async fn a_candle_day_s_replay_reads_the_earlier_sessions_as_its_minutes_run_does() {
    let mut spec = put_credit();
    spec["timing"]["entry"] = json!({ "between": ["09:20:00", "15:00:00"] });
    spec["entry"] = json!({
        "type": "condition", "max_entries": 1,
        "expr": r#"time >= 09:30:00 and spot > 0 and bar(spot, "1d").high - bar(spot, "1d").low < 3"#,
    });
    replays_as_its_run(spec).await;
}

async fn replays_as_its_run(spec: Value) {
    let (app, ann, strategy) = ready_with(spec).await;
    let (wanted, metrics, events) = day_run(&app, &ann, strategy).await;
    assert!(!wanted.is_empty());
    let reply = post(&app, &ann, on_candles(strategy, with_iv())).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    assert_eq!(reply.body["source"], "candles");
    let id = reply.body["replay_id"].as_str().unwrap();
    let last = reply.body["grid"]["last_ts"].as_u64().unwrap();
    let heard = listen(&app, &ann, id).await;
    let moved = control(&app, &ann, id, json!({"action": "seek", "ts": last})).await;
    assert_eq!(moved.status, 200, "{}", moved.text);
    let end = wait_for(&heard, "end").await;
    let fills: Vec<Value> = heard.rows("fill", "fills").iter().map(fill_of).collect();
    assert_eq!(fills, wanted);
    assert_eq!(end["summary"], metrics);
    let heard_events: Vec<Value> = heard
        .rows("event", "events")
        .iter()
        .map(heard_event)
        .collect();
    assert_eq!(heard_events, events);
    assert!(!events.is_empty());
    let labels = end["summary"]["labels"].as_array().unwrap();
    assert!(
        labels.iter().any(|label| label
            .as_str()
            .is_some_and(|text| text.starts_with("OHLC 1m (FYERS)"))),
        "{labels:?}"
    );
    heard.hang_up();
    app.stop().await;
}

#[tokio::test]
async fn a_candle_day_asks_for_every_candle_setting_and_names_each_one_missing() {
    let (app, ann, strategy) = ready().await;
    let mut asked = on_candles(strategy, json!({}));
    asked["strategy"]["bar_timeframe"] = Value::Null;
    let reply = post(&app, &ann, asked).await;
    assert_eq!(reply.status, 400, "{}", reply.text);
    let paths: Vec<&str> = reply.body["error"]["details"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|detail| detail["path"].as_str())
        .collect();
    assert_eq!(
        paths,
        ["bar_timeframe", "candles.path", "candles.slippage_paise"],
        "{}",
        reply.text
    );
    let mut touch = on_candles(strategy, with_iv());
    touch["strategy"]["fill_model"] = json!("next_touch");
    let reply = post(&app, &ann, touch).await;
    assert_eq!(reply.status, 400, "{}", reply.text);
    assert_eq!(reply.body["error"]["details"][0]["path"], "fill_model");
    let mut archive = on_candles(strategy, with_iv());
    archive["source"] = json!("archive");
    let reply = post(&app, &ann, archive).await;
    assert_eq!(reply.status, 400, "{}", reply.text);
    let details = reply.body["error"]["details"].as_array().unwrap();
    assert!(
        details.iter().any(|detail| detail["path"] == "candles"),
        "{}",
        reply.text
    );
    app.stop().await;
}

#[tokio::test]
async fn a_candle_day_refuses_what_its_minutes_run_refuses() {
    let (app, ann, strategy) = ready().await;
    let mut five = on_candles(strategy, with_iv());
    five["strategy"]["fill_delay_seconds"] = json!(2);
    let reply = post(&app, &ann, five).await;
    assert_eq!(reply.status, 400, "{}", reply.text);
    let mut later = on_candles(strategy, with_iv());
    later["date"] = json!("2026-08-03");
    let reply = post(&app, &ann, later).await;
    assert!([404, 422].contains(&reply.status), "{}", reply.text);
    app.stop().await;
}
