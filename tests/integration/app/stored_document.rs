use crate::limits::support::{Ready, ready};
use crate::replays::REPLAYS;
use crate::runs::{RUNS, post_run, run_body};
use crate::sweeps::{grid_body, post};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::backtest::record::RUN_FILE;

const STOP: &str = "/overall_risk/stop_loss/value_paise";

fn refused_later(ready: &Ready) {
    let work = &ready.work;
    let file = run_folder(work.app.data_path(), work.owner_id, ready.run).join(RUN_FILE);
    let mut record: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    record["document"]["overall_risk"]["stop_loss"]["value_paise"] = json!(600_000);
    std::fs::write(&file, record.to_string()).unwrap();
}

async fn saved_later(ready: &Ready) -> i32 {
    let work = &ready.work;
    sqlx::query(
        "insert into strategy_versions \
        (strategy_id, version, owner_id, created_by, spec, schema_version) \
        select strategy_id, 2, owner_id, created_by, \
        jsonb_set(spec, '{overall_risk,stop_loss,value_paise}', '600000'), schema_version \
        from strategy_versions where strategy_id = $1 and version = 1",
    )
    .bind(work.strategy)
    .execute(&work.app.pool)
    .await
    .unwrap();
    2
}

fn names_the_stop(reply: &crate::app::Reply) {
    assert_eq!(reply.status, 422, "{}", reply.text);
    let details = reply.body["error"]["details"].as_array().unwrap();
    assert!(
        details.iter().any(|issue| issue["path"] == STOP),
        "{}",
        reply.text
    );
}

#[tokio::test]
async fn a_run_whose_saved_document_a_later_rule_refuses_still_reads_and_adjusts() {
    let ready = ready().await;
    refused_later(&ready);
    let work = &ready.work;
    let path = format!("{RUNS}/{}/trades?adjustment=base&limit=500", ready.run);
    let trades = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(trades.status, 200, "{}", trades.text);
    let items = trades.body["items"].as_array().unwrap();
    assert!(!items.is_empty());
    assert!(
        items.iter().all(|item| item["position"].is_u64()),
        "{}",
        trades.text
    );
    assert_eq!(trades.body["metrics"]["trades_counted"], "positions");
    let adjusted = format!("{RUNS}/{}/adjustments", ready.run);
    let body = json!({ "settings": { "slippage_pct": "1.0" } });
    let reply = work
        .app
        .call(Method::POST, &adjusted, &work.owner, Some(body))
        .await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_new_run_sweep_or_replay_of_a_saved_version_that_no_longer_validates_names_its_issues() {
    let ready = ready().await;
    let version = saved_later(&ready).await;
    let work = &ready.work;
    let mut body = run_body(work.strategy, "2026-10-26", "2026-10-28");
    body["strategy_version"] = json!(version);
    names_the_stop(&post_run(&work.app, &work.owner, body).await);
    let mut swept = grid_body(work.strategy);
    swept["strategy_version"] = json!(version);
    names_the_stop(&post(&work.app, &work.owner, swept).await);
    let attached = json!({
        "date": "2026-10-26", "underlying": "NIFTY",
        "strategy": {
            "strategy_id": work.strategy, "strategy_version": version,
            "fill_model": "next_touch", "capital_paise": 50_000_000,
        },
    });
    let reply = work
        .app
        .call(Method::POST, REPLAYS, &work.owner, Some(attached))
        .await;
    names_the_stop(&reply);
    ready.work.app.stop().await;
}
