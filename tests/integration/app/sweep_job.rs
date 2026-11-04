use crate::limits::support::{Ready, ready};
use crate::sweeps::{SWEEPS, grid_body, post};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_app::jobs::sweep::sweep_folder;
use ssp_app::jobs::sweep_end::{SweepEnd, mirror};
use ssp_core::results::plain::plain_rows;
use std::time::Duration as Wait;
use time::Duration;
use uuid::Uuid;

pub async fn status_of(ready: &Ready, id: Uuid) -> String {
    sqlx::query_scalar("select status from sweeps where id = $1")
        .bind(id)
        .fetch_one(&ready.work.app.pool)
        .await
        .unwrap()
}

pub async fn swept(ready: &Ready) -> Uuid {
    let work = &ready.work;
    let reply = post(&work.app, &work.owner, grid_body(work.strategy)).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let id = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    tokio::time::timeout(Wait::from_secs(60), async {
        while !["done", "failed"].contains(&status_of(ready, id).await.as_str()) {
            tokio::time::sleep(Wait::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(status_of(ready, id).await, "done");
    id
}

fn net_of(metrics: &Value) -> i64 {
    metrics["net_pnl"]["value"].as_i64().unwrap()
}

async fn trial_metrics(ready: &Ready, id: Uuid) -> Vec<(Uuid, Value)> {
    sqlx::query_as::<_, (Uuid, sqlx::types::Json<Value>)>(
        "select id, metrics from runs where sweep_id = $1 order by trial_index",
    )
    .bind(id)
    .fetch_all(&ready.work.app.pool)
    .await
    .unwrap()
    .into_iter()
    .map(|(id, metrics)| (id, metrics.0))
    .collect()
}

#[tokio::test]
async fn a_finished_sweep_records_each_trial_its_ledger_and_its_summary() {
    let ready = ready().await;
    let id = swept(&ready).await;
    let work = &ready.work;
    let pool = &work.app.pool;
    let trials = trial_metrics(&ready, id).await;
    assert_eq!(trials.len(), 6);
    let counted: Vec<(Uuid, Option<i64>, String, i32)> = sqlx::query_as(
        "select r.id, r.results_bytes, t.daily_path, t.trial_index from runs r \
         join trial_ledger t on t.run_id = r.id and t.source = 'sweep_trial' \
         where r.sweep_id = $1 and t.sweep_id = $1 order by t.trial_index",
    )
    .bind(id)
    .fetch_all(pool)
    .await
    .unwrap();
    assert_eq!(counted.len(), 6);
    for (run, bytes, daily, _) in &counted {
        assert!(bytes.unwrap() > 0, "{run}");
        assert!(work.app.data_path().join(daily).is_file(), "{daily}");
    }
    let family: i64 =
        sqlx::query_scalar("select trials_total from family_trial_counts where strategy_id = $1")
            .bind(work.strategy)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(family, 7, "the run and six trials over one range");
    let folder = sweep_folder(work.app.data_path(), work.owner_id, id);
    for file in ["summary.parquet", "analysis/base/view/summary.parquet"] {
        let rows = plain_rows(&folder.join(file)).unwrap();
        assert_eq!(rows.len(), 6, "{file}");
        assert_eq!(rows[0]["run_id"], json!(trials[0].0), "{file}");
        assert!(rows[0]["parameters"].as_str().unwrap().contains("sl_pct"));
    }
    let bytes: Option<i64> = sqlx::query_scalar("select results_bytes from sweeps where id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap();
    assert!(bytes.unwrap() > 0);
    let known: bool =
        sqlx::query_scalar("select storage_known from user_storage where owner_id = $1")
            .bind(work.owner_id)
            .fetch_one(pool)
            .await
            .unwrap();
    assert!(known);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_finished_sweep_names_its_best_trial_and_queues_its_analysis() {
    let ready = ready().await;
    let id = swept(&ready).await;
    let work = &ready.work;
    let path = format!("{SWEEPS}/{id}");
    let read = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(read.body["status"], "done");
    assert_eq!(read.body["trials_done"], 6);
    let trials = trial_metrics(&ready, id).await;
    let best = trials
        .iter()
        .map(|(_, metrics)| net_of(metrics))
        .max()
        .unwrap();
    assert_eq!(
        net_of(&read.body["best_trial"]["metrics"]),
        best,
        "{}",
        read.text
    );
    assert_eq!(read.body["lifetime_trials"], 7);
    let analysis = read.body["analysis_id"].as_str().unwrap();
    let row = work
        .app
        .call(
            Method::GET,
            &format!("/api/v1/analyses/{analysis}"),
            &work.owner,
            None,
        )
        .await;
    assert_eq!(row.body["subject_kind"], "sweep", "{}", row.text);
    assert_eq!(row.body["subject_ids"], json!([id]));
    assert_eq!(row.body["kind"], "full");
    let output: String = sqlx::query_scalar("select output_path from analyses where id = $1")
        .bind(analysis.parse::<Uuid>().unwrap())
        .fetch_one(&work.app.pool)
        .await
        .unwrap();
    assert!(work.app.data_path().join(output).join("view").is_dir());
    let jobs: i64 = sqlx::query_scalar(
        "select count(*) from jobs where kind = 'analysis' and target->>'analysis_id' = $1",
    )
    .bind(analysis)
    .fetch_one(&work.app.pool)
    .await
    .unwrap();
    assert_eq!(jobs, 1);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn the_trial_at_the_strategys_own_value_equals_the_run_of_that_value() {
    let ready = ready().await;
    let id = swept(&ready).await;
    let work = &ready.work;
    let lone: sqlx::types::Json<Value> =
        sqlx::query_scalar("select metrics from runs where id = $1")
            .bind(ready.run)
            .fetch_one(&work.app.pool)
            .await
            .unwrap();
    let at_25: sqlx::types::Json<Value> = sqlx::query_scalar(
        "select metrics from runs where sweep_id = $1 and (parameters->>'sl_pct')::int = 25",
    )
    .bind(id)
    .fetch_one(&work.app.pool)
    .await
    .unwrap();
    assert_eq!(net_of(&at_25.0), net_of(&lone.0));
    ready.work.app.stop().await;
}

#[tokio::test]
async fn every_route_of_a_run_reads_a_trial_adjustments_included() {
    let ready = ready().await;
    let id = swept(&ready).await;
    let work = &ready.work;
    let (trial, _) = trial_metrics(&ready, id).await.remove(2);
    let run = format!("/api/v1/runs/{trial}");
    for route in [
        "",
        "/metrics",
        "/daily",
        "/trades",
        "/fills",
        "/breakdown?by=dte",
    ] {
        let path = format!("{run}{route}");
        let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
        assert_eq!(reply.status, 200, "{route}: {}", reply.text);
    }
    for route in ["/equity", "/events"] {
        let path = format!("{run}{route}");
        let reply = work.app.call(Method::GET, &path, &work.owner, None).await;
        assert_eq!(reply.status, 404, "{route}: {}", reply.text);
    }
    let path = format!("{run}/adjustments");
    let body = json!({"settings": {"slippage_pct_ppb": 1_000_000_000i64}});
    let reply = work
        .app
        .call(Method::POST, &path, &work.owner, Some(body))
        .await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    assert!(
        reply.body["metrics"]["net_pnl"].is_object(),
        "{}",
        reply.text
    );
    assert!(
        run_folder(work.app.data_path(), work.owner_id, trial)
            .join("run.json")
            .is_file()
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_sweep_that_ends_early_keeps_a_counter_and_marks_what_never_ran() {
    let ready = ready().await;
    let work = &ready.work;
    let pool = &work.app.pool;
    let id = swept(&ready).await;
    sqlx::query("update runs set status = 'queued' where sweep_id = $1 and trial_index > 3")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
    let mut connection = pool.acquire().await.unwrap();
    let data = work.app.data_path();
    let now = work.app.clock.now_at(Duration::minutes(1));
    mirror(
        &mut connection,
        Some(data),
        id,
        SweepEnd::Failed("the day broke"),
        now,
    )
    .await
    .unwrap();
    drop(connection);
    let (status, bytes): (String, Option<i64>) =
        sqlx::query_as("select status, results_bytes from sweeps where id = $1")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(status, "failed");
    assert!(bytes.unwrap() > 0);
    let failed: Vec<(String, Option<String>)> =
        sqlx::query_as("select status, error from runs where sweep_id = $1 and trial_index > 3")
            .bind(id)
            .fetch_all(pool)
            .await
            .unwrap();
    assert_eq!(failed.len(), 2);
    assert!(
        failed
            .iter()
            .all(|(status, error)| status == "failed" && error.as_deref() == Some("the day broke"))
    );
    let done: i64 =
        sqlx::query_scalar("select count(*) from runs where sweep_id = $1 and status = 'done'")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(done, 4);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn deleting_a_finished_sweep_keeps_its_series_and_its_count() {
    let ready = ready().await;
    let id = swept(&ready).await;
    let work = &ready.work;
    let pool = &work.app.pool;
    let trials = trial_metrics(&ready, id).await;
    let path = format!("{SWEEPS}/{id}");
    let deleted = work
        .app
        .call(Method::DELETE, &path, &work.owner, None)
        .await;
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    let data = work.app.data_path();
    assert!(!sweep_folder(data, work.owner_id, id).exists());
    assert!(!run_folder(data, work.owner_id, trials[0].0).exists());
    let paths: Vec<String> =
        sqlx::query_scalar("select daily_path from trial_ledger where sweep_id = $1")
            .bind(id)
            .fetch_all(pool)
            .await
            .unwrap();
    assert_eq!(paths.len(), 6);
    assert!(
        paths.iter().all(|path| data.join(path).is_file()),
        "{paths:?}"
    );
    let family: i64 =
        sqlx::query_scalar("select trials_total from family_trial_counts where strategy_id = $1")
            .bind(work.strategy)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(family, 7);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_resumed_sweep_runs_no_finished_trial_again() {
    let held = crate::sweeps::held().await;
    let app = &held.app;
    let reply = post(app, &held.ann, grid_body(held.strategy)).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let id: Uuid = reply.body["sweep_id"].as_str().unwrap().parse().unwrap();
    let kept = json!({"net_pnl": {"value": 123, "n": 1, "unit": "paise"}});
    sqlx::query(
        "update runs set status = 'done', metrics = $2, results_bytes = 0 \
         where sweep_id = $1 and trial_index = 0",
    )
    .bind(id)
    .bind(&kept)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query("update sweeps set trials_done = 1 where id = $1")
        .bind(id)
        .execute(&app.pool)
        .await
        .unwrap();
    app.clock.advance(Duration::hours(6));
    let status = || async {
        let status: String = sqlx::query_scalar("select status from sweeps where id = $1")
            .bind(id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        status
    };
    tokio::time::timeout(Wait::from_secs(60), async {
        while !["done", "failed"].contains(&status().await.as_str()) {
            tokio::time::sleep(Wait::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(status().await, "done");
    let rows: Vec<sqlx::types::Json<Value>> =
        sqlx::query_scalar("select metrics from runs where sweep_id = $1 order by trial_index")
            .bind(id)
            .fetch_all(&app.pool)
            .await
            .unwrap();
    assert_eq!(rows[0].0, kept, "the finished trial ran again");
    assert!(rows[1..].iter().all(|row| row.0 != kept));
    let done: i32 = sqlx::query_scalar("select trials_done from sweeps where id = $1")
        .bind(id)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(done, 6);
    held.app.stop().await;
}

#[tokio::test]
async fn a_sweep_running_at_the_open_goes_back_to_the_queue_with_its_finished_trials() {
    let ready = ready().await;
    let work = &ready.work;
    let pool = &work.app.pool;
    let id = swept(&ready).await;
    let mut connection = pool.acquire().await.unwrap();
    let now = work.app.clock.now_at(Duration::minutes(1));
    mirror(&mut connection, None, id, SweepEnd::Queued, now)
        .await
        .unwrap();
    drop(connection);
    assert_eq!(status_of(&ready, id).await, "queued");
    let done: i64 =
        sqlx::query_scalar("select count(*) from runs where sweep_id = $1 and status = 'done'")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap();
    assert_eq!(done, 6);
    ready.work.app.stop().await;
}
