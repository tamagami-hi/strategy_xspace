use crate::limits::support::{Ready, ready};
use crate::strategy::{create, edited};
use crate::sweeps::{SWEEPS, grid_body};
use reqwest::Method;
use serde_json::{Value, json};
use std::time::Duration as Wait;
use uuid::Uuid;

const WALK: &str = "/api/v1/sweeps/walk-forward";

fn body(strategy: Uuid) -> Value {
    let mut body = grid_body(strategy);
    body["date_from"] = json!("2026-10-23");
    body["split"] = json!({
        "in_sample_days": 1, "out_of_sample_days": 1, "anchored": false, "step_days": 1,
    });
    body
}

async fn post(ready: &Ready, body: Value) -> crate::app::Reply {
    let work = &ready.work;
    work.app
        .call(Method::POST, WALK, &work.owner, Some(body))
        .await
}

async fn finished(ready: &Ready, id: Uuid) {
    let pool = &ready.work.app.pool;
    let status = || async {
        let status: String = sqlx::query_scalar("select status from sweeps where id = $1")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap();
        status
    };
    tokio::time::timeout(Wait::from_secs(90), async {
        while !["done", "failed"].contains(&status().await.as_str()) {
            tokio::time::sleep(Wait::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(status().await, "done");
}

async fn walked(ready: &Ready) -> Uuid {
    let reply = post(ready, body(ready.work.strategy)).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    assert_eq!(reply.body["trials_total"], 14, "{}", reply.text);
    assert!(reply.body["job_id"].is_string());
    let id = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    finished(ready, id).await;
    id
}

#[derive(sqlx::FromRow)]
struct Row {
    window_index: i32,
    is_oos: bool,
    parameters: sqlx::types::Json<Value>,
    metrics: sqlx::types::Json<Value>,
    date_from: String,
    date_to: String,
}

async fn rows_of(ready: &Ready, id: Uuid) -> Vec<Row> {
    sqlx::query_as(
        "select window_index, is_oos, parameters, metrics, date_from::text as date_from, \
         date_to::text as date_to from runs where sweep_id = $1 order by trial_index",
    )
    .bind(id)
    .fetch_all(&ready.work.app.pool)
    .await
    .unwrap()
}

fn net(row: &Row) -> i64 {
    row.metrics.0["net_pnl"]["value"].as_i64().unwrap()
}

#[tokio::test]
async fn each_window_tests_out_of_sample_the_best_it_found_in_sample() {
    let ready = ready().await;
    let id = walked(&ready).await;
    let rows = rows_of(&ready, id).await;
    assert_eq!(rows.len(), 14);
    for window in [0, 1] {
        let held: Vec<&Row> = rows
            .iter()
            .filter(|row| row.window_index == window)
            .collect();
        let (tested, trained): (Vec<&&Row>, Vec<&&Row>) = held.iter().partition(|row| row.is_oos);
        assert_eq!((tested.len(), trained.len()), (1, 6), "window {window}");
        let best = trained.iter().map(|row| net(row)).max().unwrap();
        let winners: Vec<&Value> = trained
            .iter()
            .filter(|row| net(row) == best)
            .map(|row| &row.parameters.0)
            .collect();
        assert!(
            winners.contains(&&tested[0].parameters.0),
            "window {window}"
        );
        assert!(trained[0].date_to < tested[0].date_from, "window {window}");
        assert_eq!(tested[0].date_from, tested[0].date_to);
    }
    assert_eq!(
        rows[6].date_from, rows[7].date_from,
        "the second window starts at the first's test"
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_walk_forward_reads_as_a_sweep_with_its_split_and_a_summary_of_every_trial() {
    let ready = ready().await;
    let id = walked(&ready).await;
    let work = &ready.work;
    let path = format!("{SWEEPS}/{id}");
    let read = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(read.body["kind"], "walk_forward", "{}", read.text);
    assert_eq!(read.body["search"], "grid");
    assert_eq!(read.body["split"]["in_sample_days"], 1);
    assert_eq!(read.body["trials_done"], 14);
    assert!(read.body["analysis_id"].is_string(), "{}", read.text);
    let trials = format!("{path}/trials?limit=20");
    let listed = work.app.call(Method::GET, &trials, &work.owner, None).await;
    let items = listed.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 14, "{}", listed.text);
    assert_eq!(items[6]["is_oos"], true);
    assert_eq!(items[6]["window"], 0);
    assert_eq!(items[7]["is_oos"], false);
    assert_eq!(items[7]["window"], 1);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_split_that_cannot_be_walked_is_refused() {
    let ready = ready().await;
    let strategy = ready.work.strategy;
    let with = |edit: &dyn Fn(&mut Value)| {
        let mut body = body(strategy);
        edit(&mut body);
        body
    };
    for (body, status) in [
        (with(&|body| body["split"] = Value::Null), 400),
        (with(&|body| body["split"]["extra"] = json!(1)), 400),
        (with(&|body| body["cpcv_groups"] = json!(3)), 400),
        (with(&|body| body["cpcv_groups"] = json!(100)), 400),
        (with(&|body| body["kind"] = json!("guess")), 400),
        (with(&|body| body["paths"] = json!([])), 400),
        (
            with(&|body| body["split"]["in_sample_days"] = json!(50)),
            422,
        ),
        (with(&|body| body["split"]["step_days"] = json!(0)), 422),
    ] {
        let reply = post(&ready, body.clone()).await;
        assert_eq!(reply.status, status, "{body}: {}", reply.text);
    }
    ready.work.app.stop().await;
}

#[tokio::test]
async fn cpcv_groups_are_kept_for_the_analysis() {
    let ready = ready().await;
    let mut asked = body(ready.work.strategy);
    asked["cpcv_groups"] = json!(2);
    let reply = post(&ready, asked).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let id: Uuid = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    finished(&ready, id).await;
    let split: Value = sqlx::query_scalar("select split from sweeps where id = $1")
        .bind(id)
        .fetch_one(&ready.work.app.pool)
        .await
        .unwrap();
    assert_eq!(split["cpcv_groups"], 2);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_strategy_that_carries_a_position_waits_for_purging() {
    let ready = ready().await;
    let work = &ready.work;
    let spec = edited(|spec| {
        spec["strategy_type"] = json!({"type": "btst", "exit_next_day_at": "09:20:00"});
        spec["timing"]["exit_time"] = Value::Null;
    });
    let made = create(&work.app, &work.owner, "carried", spec).await;
    assert_eq!(made.status, 201, "{}", made.text);
    let strategy: Uuid = made.body["id"].as_str().unwrap().parse().unwrap();
    let reply = post(&ready, body(strategy)).await;
    assert_eq!(reply.status, 422, "{}", reply.text);
    assert_eq!(
        reply.body["error"]["code"], "unconfigured",
        "{}",
        reply.text
    );
    ready.work.app.stop().await;
}
