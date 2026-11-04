use super::attached::{attached_on, post, seek, wait_for};
use super::listen;
use crate::limits::support::{Work, ready};
use crate::strategy::{create, edited};
use serde_json::{Value, json};
use uuid::Uuid;

const DAY: &str = "2026-10-26";

async fn with_percentage(work: &Work, name: &str, percentage: Value) -> Uuid {
    let spec = edited(|spec| spec["slippage"]["pct_of_premium"] = percentage);
    let made = create(&work.app, &work.owner, name, spec).await;
    assert_eq!(made.status, 201, "{}", made.text);
    made.body["id"].as_str().unwrap().parse().unwrap()
}

async fn opened(work: &Work, strategy: Uuid) -> (String, Value) {
    let reply = post(&work.app, &work.owner, attached_on(strategy, DAY)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    (id, reply.body["grid"].clone())
}

fn middle_of(grid: &Value) -> u64 {
    let first = grid["first_ts"].as_u64().unwrap();
    first + (grid["last_ts"].as_u64().unwrap() - first) / 2
}

async fn state_at_middle(work: &Work, strategy: Uuid) -> Value {
    let (id, grid) = opened(work, strategy).await;
    seek(work, &id, middle_of(&grid)).await
}

#[tokio::test]
async fn the_percentage_is_its_own_line_of_the_state_and_moves_no_decision() {
    let ready = ready().await;
    let work = &ready.work;
    let charged = with_percentage(work, "half", json!(0.5)).await;
    let free = with_percentage(work, "none", json!(0)).await;
    let with = state_at_middle(work, charged).await;
    let without = state_at_middle(work, free).await;
    assert!(
        with["pnl"]["slippage_pct_paise"].as_i64().unwrap() > 0,
        "{with}"
    );
    assert_eq!(without["pnl"]["slippage_pct_paise"], 0, "{without}");
    assert_eq!(with["positions"], without["positions"]);
    assert_eq!(
        with["pnl"]["realised_paise"],
        without["pnl"]["realised_paise"]
    );
    assert_eq!(
        with["pnl"]["charges_paise"],
        without["pnl"]["charges_paise"]
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_version_with_no_percentage_has_no_line_to_show() {
    let ready = ready().await;
    let work = &ready.work;
    let unset = with_percentage(work, "unset", Value::Null).await;
    let state = state_at_middle(work, unset).await;
    assert!(state["pnl"]["slippage_pct_paise"].is_null(), "{state}");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn the_line_ends_at_the_figure_the_day_s_summary_gives() {
    let ready = ready().await;
    let work = &ready.work;
    let charged = with_percentage(work, "half", json!(0.5)).await;
    let (id, grid) = opened(work, charged).await;
    let heard = listen(&work.app, &work.owner, &id).await;
    let start = seek(work, &id, grid["first_ts"].as_u64().unwrap()).await;
    assert_eq!(start["pnl"]["slippage_pct_paise"], 0, "{start}");
    let last = seek(work, &id, grid["last_ts"].as_u64().unwrap()).await;
    let end = wait_for(&heard, "end").await;
    let total = &end["summary"]["slippage_pct"]["value"];
    assert!(total.as_i64().unwrap() > 0, "{end}");
    assert_eq!(&last["pnl"]["slippage_pct_paise"], total, "{last}");
    heard.hang_up();
    ready.work.app.stop().await;
}
