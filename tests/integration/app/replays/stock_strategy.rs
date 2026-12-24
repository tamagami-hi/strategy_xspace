use super::attached::{post, seek, wait_for};
use super::listen;
use crate::app::{Auth, TestApp};
use crate::runs::{post_run, run_body};
use crate::store_jobs::settled;
use crate::strategy::{create, edited};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::results::json::read_json;
use std::path::Path;
use std::time::Duration as Wait;
use uuid::Uuid;

pub(super) const DAY: &str = "2026-10-29";
pub(super) const STOCK: &str = "M&M";

pub(super) struct Stocked {
    pub(super) app: TestApp,
    pub(super) owner: Auth,
    owner_id: Uuid,
}

pub(super) async fn stocked() -> Stocked {
    let archive = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/examples/matrix-runs/regular");
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap()))]).await;
    let admin = app.admin().await;
    let owner = app.user(&admin, "ann").await;
    sqlx::query(
        "insert into lot_sizes (underlying, instrument_kind, lot_size, first_expiry, source, \
         verified, note) values ('M&M', 'equity', 1, '2026-10-01', 'test', true, 'test')",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    settled(&app).await;
    let owner_id = sqlx::query_scalar("select id from users where username = 'ann'")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    Stocked {
        app,
        owner,
        owner_id,
    }
}

pub(super) fn equity_of(symbol: &str) -> Value {
    leaving_at(symbol, "09:15:04")
}

fn leaving_at(symbol: &str, exit: &str) -> Value {
    edited(|spec| {
        spec["underlying"] = json!({"type": "stock", "symbol": symbol});
        spec["legs"].as_array_mut().unwrap().truncate(1);
        spec["legs"][0]["instrument"] = json!({"type": "equity"});
        spec["legs"][0]["strike"] = Value::Null;
        spec["legs"][0]["risk"]["stop_loss"] = Value::Null;
        spec["legs"][0]["risk"]["target"] = Value::Null;
        spec["legs"][0]["reentry"] = Value::Null;
        spec["overall_risk"] = Value::Null;
        spec["timing"]["entry"]["at"] = json!("09:15:00");
        spec["timing"]["exit_time"] = json!(exit);
        spec["filters"]["dte"] = Value::Null;
    })
}

pub(super) async fn strategy(stocked: &Stocked, name: &str, spec: Value) -> Uuid {
    let made = create(&stocked.app, &stocked.owner, name, spec).await;
    assert_eq!(made.status, 201, "{}", made.text);
    made.body["id"].as_str().unwrap().parse().unwrap()
}

async fn finished(stocked: &Stocked, run: Uuid) {
    tokio::time::timeout(Wait::from_secs(60), async {
        loop {
            let status: String = sqlx::query_scalar("select status from runs where id = $1")
                .bind(run)
                .fetch_one(&stocked.app.pool)
                .await
                .unwrap();
            if status == "failed" {
                let error: Option<String> = sqlx::query_scalar(
                    "select error from jobs where status = 'failed' order by created_at desc limit 1",
                )
                .fetch_one(&stocked.app.pool)
                .await
                .unwrap();
                panic!("the run failed: {error:?}");
            }
            if status == "done" {
                return;
            }
            tokio::time::sleep(Wait::from_millis(50)).await;
        }
    })
    .await
    .expect("the run is still going");
}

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

pub(super) fn attached(strategy: Uuid, underlying: &str) -> Value {
    json!({
        "date": DAY, "underlying": underlying,
        "strategy": {
            "strategy_id": strategy, "strategy_version": 1,
            "fill_model": "next_touch", "capital_paise": 50_000_000,
        },
    })
}

async fn replay_matches_run(spec: Value) {
    matches_run(stocked().await, spec).await;
}

async fn matches_run(stocked: Stocked, spec: Value) {
    let strategy = strategy(&stocked, "the M&M shares", spec).await;
    let mut body = run_body(strategy, DAY, DAY);
    body["accepted_warnings"] = json!(["W_DTE_NO_EXPIRY"]);
    let posted = post_run(&stocked.app, &stocked.owner, body).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    finished(&stocked, run).await;
    let path = format!("/api/v1/runs/{run}/fills?limit=500");
    let reply = stocked
        .app
        .call(Method::GET, &path, &stocked.owner, None)
        .await;
    let wanted: Vec<Value> = reply.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(fill_of)
        .collect();
    assert!(!wanted.is_empty(), "the run made no fill: {}", reply.text);
    let folder = run_folder(stocked.app.data_path(), stocked.owner_id, run);
    let metrics: Value = read_json(&folder.join("metrics.json")).unwrap();
    let opened = post(&stocked.app, &stocked.owner, attached(strategy, STOCK)).await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    assert_eq!(opened.body["chain"], Value::Null);
    let id = opened.body["replay_id"].as_str().unwrap();
    let last = opened.body["grid"]["last_ts"].as_u64().unwrap();
    let heard = listen(&stocked.app, &stocked.owner, id).await;
    let work = crate::limits::support::Work {
        app: stocked.app,
        admin: stocked.owner.clone(),
        owner: stocked.owner,
        owner_id: stocked.owner_id,
        strategy,
    };
    seek(&work, id, last).await;
    let end = wait_for(&heard, "end").await;
    let fills: Vec<Value> = heard.rows("fill", "fills").iter().map(fill_of).collect();
    assert_eq!(fills, wanted);
    assert_eq!(end["summary"], metrics);
    let states = heard.named("state");
    let state = states.last().unwrap();
    assert_eq!(state["positions"], json!([]), "{state}");
    heard.hang_up();
    work.app.stop().await;
}

#[tokio::test]
async fn a_stock_strategy_s_replay_gives_its_run_s_fills_and_every_figure() {
    replay_matches_run(equity_of(STOCK)).await;
}

#[tokio::test]
async fn a_replay_names_a_proposed_split_as_its_run_does() {
    let stocked = stocked().await;
    sqlx::query(
        "insert into stock_splits (symbol, first_day, new_shares, old_shares, kind, source, \
         entered_at) values ('M&M', '2026-11-30', 2, 1, 'bonus', 'test', now())",
    )
    .execute(&stocked.app.pool)
    .await
    .unwrap();
    matches_run(stocked, equity_of(STOCK)).await;
}

#[tokio::test]
async fn an_equity_strategy_s_dte_filter_is_set_aside_in_its_replay_as_in_its_run() {
    let mut spec = equity_of(STOCK);
    spec["filters"]["dte"] = json!([0, 1]);
    replay_matches_run(spec).await;
}

#[tokio::test]
async fn an_exit_the_day_s_close_fills_reaches_the_replay() {
    replay_matches_run(leaving_at(STOCK, "09:15:08")).await;
}

#[tokio::test]
async fn a_position_the_close_leaves_unfilled_is_shown_closed_with_the_day() {
    replay_matches_run(leaving_at(STOCK, "15:15:00")).await;
}

#[tokio::test]
async fn a_strategy_of_another_underlying_is_refused_on_a_stock_s_day() {
    let stocked = stocked().await;
    let of_m_and_m = strategy(&stocked, "the M&M shares", equity_of(STOCK)).await;
    let of_nifty = strategy(&stocked, "the NIFTY straddle", edited(|_| {})).await;
    for (strategy, underlying) in [(of_m_and_m, "ZYDUSLIFE"), (of_nifty, STOCK)] {
        let refused = post(&stocked.app, &stocked.owner, attached(strategy, underlying)).await;
        assert_eq!(refused.status, 400, "{underlying}: {}", refused.text);
        assert_eq!(
            refused.body["error"]["details"][0]["path"], "strategy_version",
            "{}",
            refused.text
        );
    }
    stocked.app.stop().await;
}

#[tokio::test]
async fn a_stock_option_strategy_is_refused_on_a_stock_s_per_second_day_naming_why() {
    let stocked = stocked().await;
    let options = edited(|spec| {
        spec["underlying"] = json!({"type": "stock", "symbol": STOCK});
        spec["filters"]["dte"] = Value::Null;
    });
    let sold = strategy(&stocked, "the M&M straddle", options).await;
    let refused = post(&stocked.app, &stocked.owner, attached(sold, STOCK)).await;
    assert_eq!(refused.status, 422, "{}", refused.text);
    let detail = &refused.body["error"]["details"][0];
    assert_eq!(detail["path"], "/legs/0/instrument", "{}", refused.text);
    assert_eq!(detail["problem"], "E_STOCK_OPTION", "{}", refused.text);
    let message = detail["message"].as_str().unwrap();
    assert!(
        message.starts_with("the archive holds no stock options"),
        "{message}"
    );
    stocked.app.stop().await;
}
