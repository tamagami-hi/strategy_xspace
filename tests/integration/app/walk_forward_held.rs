use crate::limits::support::{Ready, Work, ready};
use crate::runs::{post_run, run_body};
use crate::strategy::{create, edited};
use crate::sweeps::{SWEEPS, grid_body};
use crate::walk_forward::{finished, post};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::backtest::left_out::left_out_trades;
use ssp_core::backtest::record::{RUN_FILE, RunRecord};
use ssp_core::results::fills::FillReason;
use ssp_core::results::json::read_json;
use ssp_core::results::table::read_table;
use ssp_core::results::trades::{TRADES_FILE, Trade};
use std::time::Duration as Wait;
use time::macros::date;
use uuid::Uuid;

const HELD_OUT: &str = "held out from the first spanning trade's decision on";

async fn held_strategy(ready: &Ready, kind: Value, change: impl FnOnce(&mut Value)) -> Uuid {
    let work = &ready.work;
    let spec = edited(|spec| {
        spec["strategy_type"] = kind;
        spec["timing"]["exit_time"] = Value::Null;
        spec["timing"]["no_reentry_after"] = Value::Null;
        change(spec);
    });
    let made = create(&work.app, &work.owner, "carried", spec).await;
    assert_eq!(made.status, 201, "{}", made.text);
    made.body["id"].as_str().unwrap().parse().unwrap()
}

async fn btst(ready: &Ready) -> Uuid {
    let kind = json!({"type": "btst", "exit_next_day_at": "09:16:00"});
    held_strategy(ready, kind, |_| {}).await
}

fn split(strategy: Uuid, from: &str, in_sample: u64) -> Value {
    let mut body = grid_body(strategy);
    body["date_from"] = json!(from);
    body["split"] = json!({
        "in_sample_days": in_sample, "out_of_sample_days": 1, "anchored": false, "step_days": 1,
    });
    body
}

fn trades_of(ready: &Ready, run: Uuid) -> Vec<Trade> {
    let work = &ready.work;
    let folder = run_folder(work.app.data_path(), work.owner_id, run);
    read_table(&folder.join(TRADES_FILE)).unwrap()
}

pub async fn finished_run(work: &Work, run: Uuid) {
    tokio::time::timeout(Wait::from_secs(60), async {
        loop {
            let status: String = sqlx::query_scalar("select status from runs where id = $1")
                .bind(run)
                .fetch_one(&work.app.pool)
                .await
                .unwrap();
            if status == "done" {
                return;
            }
            assert_ne!(status, "failed");
            tokio::time::sleep(Wait::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
}

pub async fn plain_run(ready: &Ready, strategy: Uuid, from: &str, to: &str) -> Uuid {
    let work = &ready.work;
    let posted = post_run(&work.app, &work.owner, run_body(strategy, from, to)).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    finished_run(work, run).await;
    run
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    is_oos: bool,
    metrics: sqlx::types::Json<Value>,
    date_from: String,
    date_to: String,
}

async fn rows_of(ready: &Ready, sweep: Uuid) -> Vec<Row> {
    sqlx::query_as(
        "select id, is_oos, metrics, date_from::text as date_from, date_to::text as date_to \
         from runs where sweep_id = $1 order by trial_index",
    )
    .bind(sweep)
    .fetch_all(&ready.work.app.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn a_trade_that_reaches_past_the_in_sample_is_purged_and_an_embargo_follows() {
    let ready = ready().await;
    let strategy = btst(&ready).await;
    let plain = plain_run(&ready, strategy, "2026-10-21", "2026-10-22").await;
    let entries = |trades: &[Trade]| trades.iter().map(|t| t.entry_date).collect::<Vec<_>>();
    let spanning = trades_of(&ready, plain);
    assert!(entries(&spanning).contains(&date!(2026 - 10 - 22)));
    assert!(spanning.iter().any(|trade| trade.exit_fill_id.is_none()));

    let mut body = split(strategy, "2026-10-21", 2);
    body["date_to"] = json!("2026-10-26");
    let reply = post(&ready, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    assert_eq!(reply.body["trials_total"], 7, "{}", reply.text);
    let sweep: Uuid = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    finished(&ready, sweep).await;

    let rows = rows_of(&ready, sweep).await;
    let (tested, trained): (Vec<&Row>, Vec<&Row>) = rows.iter().partition(|row| row.is_oos);
    assert_eq!((tested.len(), trained.len()), (1, 6));
    assert_eq!(tested[0].date_from, "2026-10-26", "the 23rd is embargoed");
    for row in trained {
        assert_eq!(row.date_to, "2026-10-22");
        let kept = trades_of(&ready, row.id);
        assert!(!kept.is_empty());
        assert!(kept.iter().all(|trade| trade.exit_fill_id.is_some()));
        assert!(
            entries(&kept)
                .iter()
                .all(|day| *day < date!(2026 - 10 - 22))
        );
        assert!(
            row.metrics.0["net_pnl"]["value"].is_i64(),
            "{:?}",
            row.metrics.0
        );
        let labels = row.metrics.0["labels"].to_string();
        assert!(labels.contains(HELD_OUT), "{labels}");
    }
    let closed = trades_of(&ready, tested[0].id);
    assert!(closed.iter().all(|trade| trade.exit_fill_id.is_some()));
    assert!(tested[0].metrics.0["net_pnl"]["value"].is_i64());
    assert!(tested[0].metrics.0["trades_dropped"].as_u64().unwrap() > 0);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_tested_trade_open_at_its_window_s_end_is_dropped_and_the_earlier_ones_stay() {
    let ready = ready().await;
    let strategy = btst(&ready).await;
    let mut body = split(strategy, "2026-10-19", 1);
    body["split"]["out_of_sample_days"] = json!(2);
    body["split"]["step_days"] = json!(2);
    body["date_to"] = json!("2026-10-22");
    let reply = post(&ready, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let sweep: Uuid = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    finished(&ready, sweep).await;

    let rows = rows_of(&ready, sweep).await;
    let tested: Vec<&Row> = rows.iter().filter(|row| row.is_oos).collect();
    assert_eq!(tested.len(), 1);
    assert_eq!(
        (tested[0].date_from.as_str(), tested[0].date_to.as_str()),
        ("2026-10-21", "2026-10-22")
    );
    let kept = trades_of(&ready, tested[0].id);
    assert_eq!(kept.len(), 2, "{kept:?}");
    assert!(kept.iter().all(|trade| trade.exit_fill_id.is_some()));
    assert!(kept.iter().all(|t| t.entry_date == date!(2026 - 10 - 21)));
    let metrics = &tested[0].metrics.0;
    assert!(metrics["net_pnl"]["value"].is_i64(), "{metrics:?}");
    assert!(metrics["max_drawdown"]["value"].is_i64(), "{metrics:?}");
    assert_eq!(metrics["trades_dropped"], 2, "{metrics:?}");
    let labels = metrics["labels"].to_string();
    assert!(labels.contains(&format!("2 trades {HELD_OUT}")), "{labels}");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_tested_trade_that_expired_unsettled_inside_its_window_is_left_out_and_named() {
    let ready = ready().await;
    let strategy = btst(&ready).await;
    let mut body = split(strategy, "2026-10-21", 2);
    body["split"]["out_of_sample_days"] = json!(2);
    body["split"]["step_days"] = json!(2);
    body["date_to"] = json!("2026-10-28");
    let reply = post(&ready, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let sweep: Uuid = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    finished(&ready, sweep).await;

    let rows = rows_of(&ready, sweep).await;
    let tested: Vec<&Row> = rows.iter().filter(|row| row.is_oos).collect();
    assert_eq!(tested[0].date_to, "2026-10-28", "the 27th is not archived");
    let kept = trades_of(&ready, tested[0].id);
    let unknown = kept.iter().filter(|trade| trade.exit_fill_id.is_none());
    assert!(unknown.clone().count() > 0, "{kept:?}");
    assert!(unknown.clone().all(|t| t.exit_reason == FillReason::Expiry));
    let work = &ready.work;
    let folder = run_folder(work.app.data_path(), work.owner_id, tested[0].id);
    let record: RunRecord = read_json(&folder.join(RUN_FILE)).unwrap();
    let gone = left_out_trades(&record.left_out_cycles.unwrap());
    assert!(unknown.clone().all(|trade| gone.contains(&trade.trade_id)));
    let counted = kept.iter().filter(|trade| !gone.contains(&trade.trade_id));
    let gross: i64 = counted.map(|trade| trade.gross_pnl.unwrap()).sum();
    let metrics = &tested[0].metrics.0;
    assert_eq!(metrics["gross_pnl"]["value"], json!(gross), "{metrics:?}");
    let (traded, slipped, charged) = (-692_250, 54_275, 12_282);
    assert_eq!(gross, traded);
    assert_eq!(metrics["slippage_pct"]["value"], slipped, "{metrics:?}");
    assert_eq!(metrics["charges"]["value"], charged, "{metrics:?}");
    assert_eq!(metrics["net_pnl"]["value"], traded - slipped - charged);
    let labels = metrics["labels"].to_string();
    assert!(
        labels.contains("left out: an exit had no price"),
        "{labels}"
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn the_embargo_is_the_longest_hold_of_any_trial_and_the_sweep_reports_it() {
    let ready = ready().await;
    let kind = json!({
        "type": "positional", "entry_dte": 4, "exit_dte": {"param": "exit_day"},
        "exit_at": "09:16:00",
    });
    let strategy = held_strategy(&ready, kind, |spec| {
        spec["parameters"]["exit_day"] = json!({
            "value": 1, "sweep": {"from": 0, "to": 1, "step": 1}
        });
    })
    .await;
    let reply = post(&ready, split(strategy, "2026-10-19", 1)).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let id = reply.body["sweep_id"].as_str().unwrap();
    let work = &ready.work;
    let path = format!("{SWEEPS}/{id}");
    let read = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(read.body["split"]["embargo_sessions"], 4, "{}", read.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_hold_the_range_cannot_embargo_is_refused_before_any_work() {
    let ready = ready().await;
    let strategy = btst(&ready).await;
    let reply = post(&ready, split(strategy, "2026-10-26", 1)).await;
    assert_eq!(reply.status, 422, "{}", reply.text);
    assert_eq!(reply.body["error"]["details"][0]["problem"], "E_SWEEP");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn an_anchored_split_grows_its_in_sample_and_each_end_is_purged() {
    let ready = ready().await;
    let strategy = btst(&ready).await;
    let mut body = split(strategy, "2026-10-19", 2);
    body["split"]["anchored"] = json!(true);
    body["date_to"] = json!("2026-10-26");
    let reply = post(&ready, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let sweep: Uuid = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    finished(&ready, sweep).await;
    let rows = rows_of(&ready, sweep).await;
    let (tested, trained): (Vec<&Row>, Vec<&Row>) = rows.iter().partition(|row| row.is_oos);
    let tested_days: Vec<&str> = tested.iter().map(|row| row.date_from.as_str()).collect();
    assert_eq!(tested_days, ["2026-10-22", "2026-10-23", "2026-10-26"]);
    let mut ends: Vec<&str> = trained.iter().map(|row| row.date_to.as_str()).collect();
    ends.dedup();
    assert_eq!(ends, ["2026-10-20", "2026-10-21", "2026-10-22"]);
    for row in trained {
        assert_eq!(row.date_from, "2026-10-19");
        let kept = trades_of(&ready, row.id);
        assert!(kept.iter().all(|trade| trade.exit_fill_id.is_some()));
        assert!(
            row.metrics.0["net_pnl"]["value"].is_i64(),
            "{:?}",
            row.metrics.0
        );
    }
    ready.work.app.stop().await;
}

#[tokio::test]
async fn the_last_window_ends_on_the_range_s_last_day_and_no_further() {
    let ready = ready().await;
    let strategy = btst(&ready).await;
    let mut body = split(strategy, "2026-10-21", 1);
    body["split"]["step_days"] = json!(2);
    body["date_to"] = json!("2026-10-28");
    let reply = post(&ready, body.clone()).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let sweep: Uuid = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    finished(&ready, sweep).await;
    let rows = rows_of(&ready, sweep).await;
    let tested = rows.iter().filter(|row| row.is_oos);
    let days: Vec<&str> = tested.map(|row| row.date_to.as_str()).collect();
    assert_eq!(days, ["2026-10-23", "2026-10-28"]);
    body["date_to"] = json!("2026-10-26");
    let shorter = post(&ready, body).await;
    assert_eq!(shorter.status, 202, "{}", shorter.text);
    assert_eq!(shorter.body["trials_total"], 7, "{}", shorter.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_positional_position_past_the_in_sample_is_purged_end_to_end() {
    let ready = ready().await;
    let kind = json!({
        "type": "positional", "entry_dte": 5, "exit_dte": 4, "exit_at": "09:16:00",
    });
    let strategy = held_strategy(&ready, kind, |_| {}).await;
    let plain = plain_run(&ready, strategy, "2026-10-21", "2026-10-22").await;
    let spanning = trades_of(&ready, plain);
    assert!(!spanning.is_empty());
    assert!(spanning.iter().all(|trade| trade.exit_fill_id.is_none()));

    let mut body = split(strategy, "2026-10-21", 2);
    body["date_to"] = json!("2026-10-26");
    let reply = post(&ready, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let sweep: Uuid = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    finished(&ready, sweep).await;
    let rows = rows_of(&ready, sweep).await;
    let (tested, trained): (Vec<&Row>, Vec<&Row>) = rows.iter().partition(|row| row.is_oos);
    assert_eq!(tested[0].date_from, "2026-10-26", "the 23rd is embargoed");
    for row in trained {
        assert_eq!(row.date_to, "2026-10-22");
        assert!(trades_of(&ready, row.id).is_empty());
        assert_eq!(row.metrics.0["net_pnl"]["value"], 0, "{:?}", row.metrics.0);
        let labels = row.metrics.0["labels"].to_string();
        assert!(labels.contains(HELD_OUT), "{labels}");
    }
    ready.work.app.stop().await;
}
