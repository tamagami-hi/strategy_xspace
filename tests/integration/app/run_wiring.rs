use crate::app::{Auth, TestApp};
use crate::limits::support::{Work, ready};
use crate::runs::{post_run, run_body, strategy_of};
use crate::store_jobs::{settled, stored_with};
use crate::strategy::{create, edited};
use crate::sweeps::{grid_body, post};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::archive::layout::Underlying;
use ssp_core::market_table::rows::{MarketRow, market_file};
use ssp_core::metrics::objective::OBJECTIVES;
use ssp_core::results::table::{read_table, write_table};
use std::fs;
use std::time::Duration as Wait;
use time::Duration;
use time::macros::date;
use uuid::Uuid;

async fn finished(app: &TestApp, run: Uuid) {
    let status = || async {
        let status: String = sqlx::query_scalar("select status from runs where id = $1")
            .bind(run)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        status
    };
    tokio::time::timeout(Wait::from_secs(30), async {
        while !["done", "failed"].contains(&status().await.as_str()) {
            tokio::time::sleep(Wait::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(status().await, "done");
}

async fn run_of(app: &TestApp, auth: &Auth, strategy: Uuid, from: &str, to: &str) -> Uuid {
    let reply = post_run(app, auth, run_body(strategy, from, to)).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    finished(app, run).await;
    run
}

fn sessions_before() -> Vec<MarketRow> {
    let row = |index: i64| MarketRow {
        date: date!(2026 - 09 - 01) + Duration::days(index),
        spot_open: None,
        spot_close: None,
        vix_open: None,
        vix_close: Some(1_400 + index * 10),
        realised_var_1s: None,
        atm_iv_open: None,
        atm_iv_close: None,
    };
    (0..21).map(row).collect()
}

fn seeded(work: &Work) {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let path = market_file(work.app.data_path(), nifty);
    let mut rows: Vec<MarketRow> = read_table(&path).unwrap();
    rows.extend(sessions_before());
    rows.sort_by_key(|row| row.date);
    write_table(&path, &rows).unwrap();
}

async fn kept_days(work: &Work, run: Uuid) -> usize {
    let path = format!("/api/v1/runs/{run}/daily?adjustment=base");
    let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let days = reply.body["days"].as_array().unwrap();
    days.iter().filter(|day| day["kept"] == true).count()
}

fn every_vix_bucket() -> Value {
    edited(|spec| {
        spec["filters"]["regimes"] = json!({"vix_bucket": ["low", "mid", "high"]});
    })
}

#[tokio::test]
async fn a_run_reads_the_market_table_a_regime_filter_needs() {
    let ready = ready().await;
    let work = &ready.work;
    let made = create(&work.app, &work.owner, "regimes", every_vix_bucket()).await;
    assert_eq!(made.status, 201, "{}", made.text);
    let strategy: Uuid = made.body["id"].as_str().unwrap().parse().unwrap();
    let unlabelled = run_of(&work.app, &work.owner, strategy, "2026-10-26", "2026-10-26").await;
    assert_eq!(kept_days(work, unlabelled).await, 0);
    seeded(work);
    let labelled = run_of(&work.app, &work.owner, strategy, "2026-10-28", "2026-10-28").await;
    assert_eq!(kept_days(work, labelled).await, 1);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_sweep_reads_the_market_table_too() {
    let ready = ready().await;
    let work = &ready.work;
    seeded(work);
    let made = create(&work.app, &work.owner, "regimes", every_vix_bucket()).await;
    let strategy: Uuid = made.body["id"].as_str().unwrap().parse().unwrap();
    let reply = post(&work.app, &work.owner, grid_body(strategy)).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let id: Uuid = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    let trial: Uuid = sqlx::query_scalar("select id from runs where sweep_id = $1 limit 1")
        .bind(id)
        .fetch_one(&work.app.pool)
        .await
        .unwrap();
    finished(&work.app, trial).await;
    assert!(kept_days(work, trial).await > 0);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_day_in_the_store_is_read_from_it_and_says_so() {
    let stored = stored_with(Some("1")).await;
    settled(&stored.app).await;
    let app = &stored.app;
    let ann = app.user(&stored.admin, "ann").await;
    let strategy = strategy_of(app, &ann, "stored", "NIFTY").await;
    let run = run_of(app, &ann, strategy, "2026-10-29", "2026-10-29").await;
    let path = format!("/api/v1/runs/{run}/daily?adjustment=base");
    let reply = app.call(Method::GET, &path, &ann, None).await;
    assert_eq!(
        reply.body["days"][0]["data_source"], "store",
        "{}",
        reply.text
    );
    stored.app.stop().await;
}

async fn sharpe_of(work: &Work, run: Uuid, view: &str) -> Value {
    let path = format!("/api/v1/runs/{run}/metrics?adjustment={view}");
    let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body["metrics"]["sharpe"].clone()
}

#[tokio::test]
async fn an_adjustment_keeping_every_day_is_the_base_view_with_its_rate() {
    let ready = ready().await;
    let work = &ready.work;
    let body = json!({"effective_from": "2026-01-01", "rate_pct": "6.50"});
    let path = "/api/v1/admin/risk-free-rates";
    let rate = work
        .app
        .call(Method::POST, path, &work.admin, Some(body))
        .await;
    assert_eq!(rate.status, 201, "{}", rate.text);
    let run = run_of(
        &work.app,
        &work.owner,
        work.strategy,
        "2026-10-19",
        "2026-10-28",
    )
    .await;
    let folder = run_folder(work.app.data_path(), work.owner_id, run);
    let view = fs::read_to_string(folder.join("analysis/base/view/view.json")).unwrap();
    let view: Value = serde_json::from_str(&view).unwrap();
    assert_eq!(
        view["risk_free_rates"].as_array().unwrap().len(),
        1,
        "{view}"
    );
    let path = format!("/api/v1/runs/{run}/adjustments");
    let body = json!({"settings": view["settings"]});
    let reply = work
        .app
        .call(Method::POST, &path, &work.owner, Some(body))
        .await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["adjustment_id"].as_str().unwrap();
    let base = sharpe_of(work, run, "base").await;
    assert!(base["value"].is_number(), "{base}");
    assert_eq!(sharpe_of(work, run, id).await, base);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn every_objective_a_sweep_may_rank_by_is_a_metric_of_a_run() {
    let ready = ready().await;
    let work = &ready.work;
    let path = format!("/api/v1/runs/{}/metrics", ready.run);
    let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
    for (key, _) in OBJECTIVES {
        assert!(reply.body["metrics"][key].is_object(), "{key}");
        assert!(!reply.body["metrics"][key]["value"].is_object(), "{key}");
        assert!(!reply.body["metrics"][key]["value"].is_array(), "{key}");
    }
    ready.work.app.stop().await;
}
