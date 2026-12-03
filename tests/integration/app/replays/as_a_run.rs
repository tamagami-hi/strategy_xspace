use super::attached::{attached_on, post, seek, wait_for};
use super::listen;
use crate::limits::support::{OUTSIDE_THE_WINDOW, Ready, Work, nse_holidays, ready};
use crate::runs::{post_run, run_body};
use crate::strategy::{create, edited};
use crate::walk_forward_held::{finished_run, plain_run};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::results::json::read_json;
use uuid::Uuid;

const DAY: &str = "2026-10-26";

async fn made(work: &Work, change: impl FnOnce(&mut Value)) -> Uuid {
    let made = create(&work.app, &work.owner, "as a run", edited(change)).await;
    assert_eq!(made.status, 201, "{}", made.text);
    made.body["id"].as_str().unwrap().parse().unwrap()
}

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

pub(super) struct Setup {
    pub(super) model: &'static str,
    pub(super) delay: Value,
    pub(super) plan: Value,
}

async fn run_with(ready: &Ready, strategy: Uuid, day: &str, setup: &Setup) -> Uuid {
    let plain = setup.delay.is_null() && setup.plan.is_null();
    if setup.model == "next_touch" && plain {
        return plain_run(ready, strategy, day, day).await;
    }
    let work = &ready.work;
    let mut body = run_body(strategy, day, day);
    body["fill_model"] = json!(setup.model);
    body["fill_delay_seconds"] = setup.delay.clone();
    body["brokerage_plan_id"] = setup.plan.clone();
    let posted = post_run(&work.app, &work.owner, body).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    finished_run(work, run).await;
    run
}

async fn run_fills(work: &Work, run: Uuid) -> Vec<Value> {
    let path = format!("/api/v1/runs/{run}/fills?limit=500");
    let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
    let items = reply.body["items"].as_array();
    let items = items.unwrap_or_else(|| panic!("{}", reply.text));
    items.iter().map(fill_of).collect()
}

async fn the_same_as_its_run(
    ready: &Ready,
    strategy: Uuid,
    day: &str,
    model: &'static str,
) -> Vec<Value> {
    the_same_at(ready, strategy, day, model, Value::Null).await
}

async fn the_same_at(
    ready: &Ready,
    strategy: Uuid,
    day: &str,
    model: &'static str,
    delay: Value,
) -> Vec<Value> {
    let setup = Setup {
        model,
        delay,
        plan: Value::Null,
    };
    the_same_end(ready, strategy, day, &setup).await.0
}

pub(super) async fn the_same_end(
    ready: &Ready,
    strategy: Uuid,
    day: &str,
    setup: &Setup,
) -> (Vec<Value>, Value) {
    let ended = ended_as_its_run(ready, strategy, day, setup).await;
    (ended.fills, ended.end)
}

pub(super) struct Ended {
    pub(super) fills: Vec<Value>,
    pub(super) end: Value,
    pub(super) state: Value,
    pub(super) run: Uuid,
}

pub(super) async fn ended_as_its_run(
    ready: &Ready,
    strategy: Uuid,
    day: &str,
    setup: &Setup,
) -> Ended {
    let work = &ready.work;
    let run = run_with(ready, strategy, day, setup).await;
    let wanted = run_fills(work, run).await;
    let folder = run_folder(work.app.data_path(), work.owner_id, run);
    let metrics: Value = read_json(&folder.join("metrics.json")).unwrap();
    let mut asked = attached_on(strategy, day);
    asked["strategy"]["fill_model"] = json!(setup.model);
    if !setup.delay.is_null() {
        asked["strategy"]["fill_delay_seconds"] = setup.delay.clone();
    }
    if !setup.plan.is_null() {
        asked["strategy"]["brokerage_plan_id"] = setup.plan.clone();
    }
    let reply = post(&work.app, &work.owner, asked).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap();
    let last = reply.body["grid"]["last_ts"].as_u64().unwrap();
    let heard = listen(&work.app, &work.owner, id).await;
    let state = seek(work, id, last).await;
    let end = wait_for(&heard, "end").await;
    let fills: Vec<Value> = heard.rows("fill", "fills").iter().map(fill_of).collect();
    assert_eq!(fills, wanted);
    assert_eq!(end["summary"], metrics);
    heard.hang_up();
    Ended {
        fills: wanted,
        end,
        state,
        run,
    }
}

#[tokio::test]
async fn an_intraday_day_gives_its_run_s_fills_and_every_figure() {
    let ready = ready().await;
    let strategy = ready.work.strategy;
    let fills = the_same_as_its_run(&ready, strategy, DAY, "next_touch").await;
    assert!(!fills.is_empty());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_fill_delay_gives_its_run_s_fills_and_every_figure() {
    let ready = ready().await;
    let strategy = ready.work.strategy;
    let next = the_same_as_its_run(&ready, strategy, DAY, "next_touch").await;
    for delay in [0, 2, 5] {
        let fills = the_same_at(&ready, strategy, DAY, "next_touch", json!(delay)).await;
        assert!(!fills.is_empty(), "delay {delay}");
        assert_ne!(fills, next, "delay {delay}");
    }
    ready.work.app.stop().await;
}

#[tokio::test]
async fn an_optimistic_fill_model_carries_its_run_s_label() {
    let ready = ready().await;
    let strategy = ready.work.strategy;
    let fills = the_same_as_its_run(&ready, strategy, DAY, "ltp").await;
    assert!(!fills.is_empty());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn expressions_warmed_and_annualised_give_their_run_s_fills_and_figures() {
    let ready = ready().await;
    nse_holidays(&ready.work, &OUTSIDE_THE_WINDOW).await;
    let strategy = made(&ready.work, |spec| {
        spec["timing"]["entry"] = json!({"between": ["09:20:00", "14:20:00"]});
        spec["timing"]["no_reentry_after"] = Value::Null;
        spec["entry"] = json!({
            "type": "condition",
            "expr": "(sma(bar(spot, \"1m\").close, 2) > 0) and \
                     (realised_vol(spot, 2, 1s) >= 0) and time >= 09:20:00",
            "max_entries": 1,
        });
    })
    .await;
    let fills = the_same_as_its_run(&ready, strategy, DAY, "next_touch").await;
    assert!(!fills.is_empty());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_held_strategy_s_day_filter_stands_it_aside_as_in_its_run() {
    let ready = ready().await;
    let strategy = made(&ready.work, |spec| {
        spec["strategy_type"] = json!({"type": "btst", "exit_next_day_at": "09:16:00"});
        spec["timing"]["exit_time"] = Value::Null;
        spec["timing"]["no_reentry_after"] = Value::Null;
        spec["filters"]["weekdays"] = json!(["tue"]);
    })
    .await;
    let fills = the_same_as_its_run(&ready, strategy, DAY, "next_touch").await;
    assert!(fills.is_empty(), "{fills:?}");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_positional_exit_on_the_last_session_before_its_dte_falls_as_in_its_run() {
    let ready = ready().await;
    let strategy = made(&ready.work, |spec| {
        spec["strategy_type"] = json!({
            "type": "positional", "entry_dte": 1, "exit_dte": 0, "exit_at": "14:00:00",
        });
        spec["timing"]["exit_time"] = Value::Null;
        spec["timing"]["no_reentry_after"] = Value::Null;
    })
    .await;
    let fills = the_same_as_its_run(&ready, strategy, DAY, "next_touch").await;
    assert!(fills.len() >= 4, "{fills:?}");
    ready.work.app.stop().await;
}
