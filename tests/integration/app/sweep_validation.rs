use crate::limits::support::{Ready, ready};
use crate::runs::{post_run, run_body};
use crate::strategy::{create, edited};
use crate::sweeps::{SWEEPS, grid_body, post};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::sweep::sweep_folder;
use ssp_core::results::SSP_SCHEMA;
use ssp_core::results::table::read_table;
use ssp_core::validation::cpcv::PathSharpe;
use ssp_core::validation::cscv::Selection;
use std::fs;
use std::time::Duration as Wait;
use uuid::Uuid;

const FROM: &str = "2026-10-19";
const TO: &str = "2026-10-28";
const WALK: &str = "/api/v1/sweeps/walk-forward";
const RUNS: &str = "/api/v1/runs";
const TOLERANCE: f64 = 1e-9;
const RUN_STATUS: &str = "select status from runs where id = $1";
const SWEEP_STATUS: &str = "select status from sweeps where id = $1";

async fn status_of(ready: &Ready, sql: &'static str, id: Uuid) -> String {
    sqlx::query_scalar(sql)
        .bind(id)
        .fetch_one(&ready.work.app.pool)
        .await
        .unwrap()
}

async fn finished(ready: &Ready, sql: &'static str, id: Uuid) {
    tokio::time::timeout(Wait::from_secs(120), async {
        while !["done", "failed"].contains(&status_of(ready, sql, id).await.as_str()) {
            tokio::time::sleep(Wait::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(status_of(ready, sql, id).await, "done");
}

async fn manual_run(ready: &Ready) -> Uuid {
    let work = &ready.work;
    let body = run_body(work.strategy, FROM, TO);
    let reply = post_run(&work.app, &work.owner, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    finished(ready, RUN_STATUS, run).await;
    run
}

async fn adjusted(ready: &Ready, run: Uuid, settings: Value) {
    let work = &ready.work;
    let path = format!("{RUNS}/{run}/adjustments");
    let body = json!({ "settings": settings });
    let reply = work
        .app
        .call(Method::POST, &path, &work.owner, Some(body))
        .await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    assert_eq!(reply.body["trial_recorded"], true);
}

fn wide_body(ready: &Ready) -> Value {
    let mut body = grid_body(ready.work.strategy);
    body["date_from"] = json!(FROM);
    body["date_to"] = json!(TO);
    body
}

async fn read(ready: &Ready, id: Uuid) -> Value {
    let work = &ready.work;
    let path = format!("{SWEEPS}/{id}");
    let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body
}

async fn swept(ready: &Ready, body: Value) -> Uuid {
    let work = &ready.work;
    let reply = post(&work.app, &work.owner, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let id = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    finished(ready, SWEEP_STATUS, id).await;
    id
}

async fn walked(ready: &Ready, body: Value) -> Uuid {
    let work = &ready.work;
    let reply = work
        .app
        .call(Method::POST, WALK, &work.owner, Some(body))
        .await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let id = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    finished(ready, SWEEP_STATUS, id).await;
    id
}

async fn family_count(ready: &Ready) -> i64 {
    sqlx::query_scalar(
        "select trials_total from family_trial_counts where strategy_id = $1 \
         and from_date = $2::date and to_date = $3::date",
    )
    .bind(ready.work.strategy)
    .bind(FROM)
    .bind(TO)
    .fetch_one(&ready.work.app.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn k_trials_m_runs_and_j_adjustments_raise_the_family_s_n_and_the_dsr_uses_it() {
    let ready = ready().await;
    let first = manual_run(&ready).await;
    manual_run(&ready).await;
    adjusted(&ready, first, json!({"slippage_pct": "1.0"})).await;
    adjusted(&ready, first, json!({"slippage_pct": "2.0"})).await;
    let (runs, adjustments) = (2, 2);
    let id = swept(&ready, wide_body(&ready)).await;
    let answer = read(&ready, id).await;
    let k = answer["trials_total"].as_i64().unwrap();
    let total = k + runs + adjustments;
    assert_eq!(family_count(&ready).await, total);
    let scope = &answer["validation"]["scopes"][0];
    assert_eq!(scope["window"], Value::Null, "{scope}");
    assert_eq!(scope["trials_total"], k);
    assert_eq!(scope["trials_left_out"], 0);
    assert_eq!(scope["family_trials"], total);
    assert_eq!(scope["family_left_out"], 0);
    assert_eq!(scope["flat_trials"], 0);
    let deflated = &scope["deflated_sharpe"];
    assert_eq!(deflated["trials_total"], total, "{deflated}");
    assert_eq!(deflated["trials_left_out"], 0);
    let value = &deflated["value"];
    assert_eq!(value["trials"], total, "{deflated}");
    let correlation = value["average_correlation"].as_f64().unwrap();
    let effective = value["effective_trials"].as_f64().unwrap();
    let wanted = correlation + (1.0 - correlation) * total as f64;
    assert!((effective - wanted).abs() < TOLERANCE, "{deflated}");
    assert_eq!(value["threshold"], 0.95);
    let adjusted_p = scope["adjusted_p_values"]["value"].as_array().unwrap();
    assert_eq!(adjusted_p.len() as i64, k, "{scope}");
    assert_eq!(scope["adjusted_p_values"]["trials_total"], total);
    assert_eq!(scope["pbo"]["trials_total"], k);
    assert_eq!(scope["carries_positions"], false, "{scope}");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_family_trial_whose_series_is_gone_leaves_the_family_s_figures_unknown() {
    let ready = ready().await;
    let run = manual_run(&ready).await;
    let daily: String = sqlx::query_scalar("select daily_path from trial_ledger where run_id = $1")
        .bind(run)
        .fetch_one(&ready.work.app.pool)
        .await
        .unwrap();
    fs::remove_file(ready.work.app.data_path().join(daily)).unwrap();
    let id = swept(&ready, wide_body(&ready)).await;
    let answer = read(&ready, id).await;
    let scope = &answer["validation"]["scopes"][0];
    let k = answer["trials_total"].as_i64().unwrap();
    assert_eq!(scope["family_trials"], k + 1, "{scope}");
    assert_eq!(scope["family_left_out"], 1);
    assert_eq!(scope["trials_left_out"], 0);
    let deflated = &scope["deflated_sharpe"];
    assert_eq!(deflated["unknown"], "trial_left_out", "{deflated}");
    assert_eq!(deflated["value"], Value::Null);
    assert_eq!(deflated["trials_left_out"], 1);
    assert_eq!(scope["haircut"]["unknown"], "trial_left_out");
    assert_eq!(scope["adjusted_p_values"]["unknown"], "trial_left_out");
    assert_eq!(scope["pbo"]["trials_left_out"], 0, "{scope}");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_second_sweep_of_the_family_counts_the_first_one_s_trials() {
    let ready = ready().await;
    let first = swept(&ready, wide_body(&ready)).await;
    let k = read(&ready, first).await["trials_total"].as_i64().unwrap();
    let second = swept(&ready, wide_body(&ready)).await;
    let answer = read(&ready, second).await;
    let scope = &answer["validation"]["scopes"][0];
    assert_eq!(scope["family_trials"], 2 * k, "{scope}");
    assert_eq!(scope["trials_total"], k);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_short_sweep_says_why_each_figure_is_unknown_and_keeps_its_counts() {
    let ready = ready().await;
    let id = swept(&ready, grid_body(ready.work.strategy)).await;
    let answer = read(&ready, id).await;
    let scope = &answer["validation"]["scopes"][0];
    assert_eq!(scope["sessions"], 2, "{scope}");
    let deflated = &scope["deflated_sharpe"];
    assert_eq!(deflated["value"], Value::Null);
    assert_eq!(deflated["unknown"], "too_few_sessions");
    assert_eq!(deflated["trials_total"], scope["family_trials"]);
    assert_eq!(scope["plateau"]["unknown"], Value::Null, "{scope}");
    ready.work.app.stop().await;
}

fn split_body(ready: &Ready) -> Value {
    let mut body = wide_body(ready);
    body["split"] = json!({
        "in_sample_days": 5, "out_of_sample_days": 1, "anchored": false, "step_days": 1,
    });
    body["cpcv_groups"] = json!(2);
    body
}

#[tokio::test]
async fn a_walk_forward_reports_each_window_over_its_own_family_and_its_own_groups() {
    let ready = ready().await;
    let id = walked(&ready, split_body(&ready)).await;
    let answer = read(&ready, id).await;
    let scopes = answer["validation"]["scopes"].as_array().unwrap();
    assert!(scopes.len() >= 2, "{answer}");
    let work = &ready.work;
    let folder = sweep_folder(work.app.data_path(), work.owner_id, id);
    let view = folder.join("analysis/base/view");
    let known = |scope: &Value| scope["pbo"]["value"].is_object();
    assert!(scopes.iter().any(known), "{answer}");
    for (at, scope) in scopes.iter().enumerate() {
        assert_eq!(scope["window"], at as i64, "{scope}");
        assert_eq!(scope["sessions"], 5, "{scope}");
        assert_eq!(scope["family_trials"], scope["trials_total"], "{scope}");
        let rows: Vec<Selection> = read_table(&view.join(format!("cscv.{at}.parquet"))).unwrap();
        let paths: Vec<PathSharpe> = read_table(&view.join(format!("cpcv.{at}.parquet"))).unwrap();
        if known(scope) {
            assert_eq!(scope["pbo"]["value"]["groups"], 2, "{scope}");
            assert_eq!(scope["pbo"]["value"]["combinations"], 2, "{scope}");
            assert_eq!(rows.len(), 2, "{scope}");
            assert_eq!(scope["cpcv_paths"]["value"]["paths"], 1, "{scope}");
            assert_eq!(scope["cpcv_paths"]["value"]["spread"], Value::Null);
            assert_eq!(paths.len(), 1, "{scope}");
        } else {
            assert_eq!(scope["pbo"]["unknown"], "constant_series", "{scope}");
            assert!(rows.is_empty(), "{scope}");
        }
    }
    ready.work.app.stop().await;
}

#[tokio::test]
async fn the_worker_s_view_holds_the_report_the_route_reads() {
    let ready = ready().await;
    let id = swept(&ready, wide_body(&ready)).await;
    let work = &ready.work;
    let folder = sweep_folder(work.app.data_path(), work.owner_id, id);
    let view = folder.join("analysis/base/view");
    let answer = read(&ready, id).await;
    let written: Value =
        serde_json::from_slice(&fs::read(view.join("validation.json")).unwrap()).unwrap();
    assert_eq!(written["ssp_schema"], SSP_SCHEMA);
    assert_eq!(written["scopes"], answer["validation"]["scopes"]);
    assert_eq!(answer["validation"]["objective"], "net_pnl");
    assert_eq!(
        answer["validation"]["sharpe_basis"],
        "pnl_no_risk_free_deduction"
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_sweep_with_no_file_reads_with_validation_null() {
    let ready = ready().await;
    let id = swept(&ready, grid_body(ready.work.strategy)).await;
    let work = &ready.work;
    let folder = sweep_folder(work.app.data_path(), work.owner_id, id);
    fs::remove_file(folder.join("validation.json")).unwrap();
    let answer = read(&ready, id).await;
    assert_eq!(answer["validation"], Value::Null);
    assert_eq!(answer["status"], "done");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_positional_sweep_has_no_paths_and_says_why() {
    let ready = ready().await;
    let work = &ready.work;
    let spec = edited(|spec| {
        spec["strategy_type"] = json!({"type": "btst", "exit_next_day_at": "09:20:00"});
        spec["timing"]["exit_time"] = Value::Null;
    });
    let made = create(&work.app, &work.owner, "held", spec).await;
    assert_eq!(made.status, 201, "{}", made.text);
    let strategy: Uuid = made.body["id"].as_str().unwrap().parse().unwrap();
    let id = swept(&ready, grid_body(strategy)).await;
    let answer = read(&ready, id).await;
    let scope = &answer["validation"]["scopes"][0];
    let paths = &scope["cpcv_paths"];
    assert_eq!(paths["unknown"], "carries_positions", "{paths}");
    assert_eq!(scope["carries_positions"], true, "{scope}");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn the_list_carries_no_validation_and_a_stranger_reads_nothing() {
    let ready = ready().await;
    let id = swept(&ready, grid_body(ready.work.strategy)).await;
    let work = &ready.work;
    let listed = work.app.call(Method::GET, SWEEPS, &work.owner, None).await;
    assert_eq!(
        listed.body["items"][0].get("validation"),
        None,
        "{}",
        listed.text
    );
    let stranger = work.app.user(&work.admin, "bob").await;
    let path = format!("{SWEEPS}/{id}");
    let reply = work.app.call(Method::GET, &path, &stranger, None).await;
    assert_eq!(reply.status, 404, "{}", reply.text);
    ready.work.app.stop().await;
}
