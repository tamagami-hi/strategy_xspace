use crate::limits::support::{Ready, adjustment, send};
use crate::market_read::job_ended;
use crate::market_read_margin::finished_with;
use crate::span_days::SpanDays;
use crate::sweep_job::swept;
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_app::clock::Clock;
use ssp_app::db::analysis_rows::{self, NewAnalysis};
use ssp_app::jobs::analysis;
use ssp_app::jobs::builder::run_folder;
use ssp_app::jobs::market_read::MARGIN;
use ssp_core::margin::rows::STORED_DAYS;
use ssp_core::results::json::read_json;
use uuid::Uuid;

#[derive(sqlx::FromRow)]
struct Margin {
    id: Uuid,
    adjustment_id: Option<Uuid>,
    output_path: String,
    automatic: bool,
    seed: String,
    parameters: sqlx::types::Json<Value>,
}

async fn margins(pool: &PgPool, run: Uuid) -> Vec<Margin> {
    sqlx::query_as(
        "select id, adjustment_id, output_path, automatic, seed::text as seed, parameters \
         from analyses where kind = 'margin' and subject_kind = 'run' \
         and subject_ids = array[$1] order by created_at, id",
    )
    .bind(run)
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn reads_of(pool: &PgPool, analysis: Uuid) -> usize {
    let jobs = jobs_of(pool, analysis).await;
    jobs.iter()
        .filter(|(_, kind)| kind == "market_read")
        .count()
}

async fn jobs_of(pool: &PgPool, analysis: Uuid) -> Vec<(Uuid, String)> {
    sqlx::query_as(
        "select id, kind from jobs where target->>'analysis_id' = $1 order by created_at, id",
    )
    .bind(analysis.to_string())
    .fetch_all(pool)
    .await
    .unwrap()
}

async fn fulls(pool: &PgPool, run: Uuid) -> i64 {
    sqlx::query_scalar(
        "select count(*) from analyses where kind = 'full' and automatic \
         and subject_ids = array[$1]",
    )
    .bind(run)
    .fetch_one(pool)
    .await
    .unwrap()
}

fn base_view(ready: &Ready) -> String {
    let folder = run_folder(std::path::Path::new(""), ready.work.owner_id, ready.run);
    folder.join("analysis/base").to_string_lossy().into_owned()
}

#[tokio::test]
async fn a_finished_run_works_out_its_base_view_s_margin_with_no_request() {
    let span = SpanDays::new();
    let ready = finished_with(Some(&span)).await;
    let pool = &ready.work.app.pool;
    let found = margins(pool, ready.run).await;
    assert_eq!(found.len(), 1, "one margin for the base view");
    let margin = &found[0];
    assert_eq!(margin.adjustment_id, None);
    assert_eq!(margin.output_path, format!("{}-margin", base_view(&ready)));
    assert!(margin.automatic);
    let derived = analysis::seed(ready.run, None, "margin").to_string();
    assert_eq!(margin.seed, derived);
    assert_eq!(margin.parameters.0, json!({}));
    let jobs = jobs_of(pool, margin.id).await;
    assert_eq!(jobs[0].1, "market_read", "{jobs:?}");
    assert_eq!(job_ended(pool, jobs[0].0).await.0, "done");
    assert_eq!(fulls(pool, ready.run).await, 1);
    let view = ready.work.app.data_path().join(&margin.output_path);
    let stored: Value = read_json(&view.join("view").join(STORED_DAYS)).unwrap();
    assert_eq!(stored, json!({"stored_from": null, "stored_to": null}));
    ready.work.app.stop().await;
}

#[tokio::test]
async fn with_no_span_folder_a_finished_run_queues_no_margin() {
    let ready = finished_with(None).await;
    let pool = &ready.work.app.pool;
    assert!(margins(pool, ready.run).await.is_empty());
    assert_eq!(fulls(pool, ready.run).await, 1);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_sweep_s_trials_work_out_no_margin() {
    let span = SpanDays::new();
    let ready = finished_with(Some(&span)).await;
    let sweep = swept(&ready).await;
    let pool = &ready.work.app.pool;
    let trials: i64 = sqlx::query_scalar(
        "select count(*) from analyses a join runs r on r.id = any(a.subject_ids) \
         where a.kind = 'margin' and r.sweep_id = $1",
    )
    .bind(sweep)
    .fetch_one(pool)
    .await
    .unwrap();
    assert_eq!(trials, 0);
    assert_eq!(margins(pool, ready.run).await.len(), 1);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_new_adjustment_works_out_its_own_view_s_margin() {
    let span = SpanDays::new();
    let ready = finished_with(Some(&span)).await;
    let applied = send(adjustment(&ready, &ready.work.owner, 1)).await;
    assert_eq!(applied.status, 201, "{}", applied.text);
    let made: Uuid = applied.body["adjustment_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let pool = &ready.work.app.pool;
    let found = margins(pool, ready.run).await;
    let views: Vec<Option<Uuid>> = found.iter().map(|margin| margin.adjustment_id).collect();
    assert_eq!(views, [None, Some(made)]);
    let folder = run_folder(std::path::Path::new(""), ready.work.owner_id, ready.run);
    let expected = folder.join(format!("analysis/{made}-margin"));
    assert_eq!(found[1].output_path, expected.to_string_lossy());
    let jobs = jobs_of(pool, found[1].id).await;
    assert_eq!(jobs[0].1, "market_read", "{jobs:?}");
    assert_eq!(job_ended(pool, jobs[0].0).await.0, "done");
    let again = send(adjustment(&ready, &ready.work.owner, 1)).await;
    assert_eq!(again.status, 200, "{}", again.text);
    assert_eq!(margins(pool, ready.run).await.len(), 2);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_view_that_has_a_margin_is_not_given_another() {
    let span = SpanDays::new();
    let ready = finished_with(Some(&span)).await;
    let pool = &ready.work.app.pool;
    let now = ready.work.app.clock.now();
    let mut connection = pool.acquire().await.unwrap();
    analysis::queue_read(
        &mut connection,
        MARGIN,
        ready.run,
        None,
        &base_view(&ready),
        now,
    )
    .await
    .unwrap();
    drop(connection);
    let found = margins(pool, ready.run).await;
    assert_eq!(found.len(), 1);
    assert_eq!(reads_of(pool, found[0].id).await, 1);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_view_whose_margin_was_asked_for_is_not_given_another() {
    let ready = finished_with(None).await;
    let pool = &ready.work.app.pool;
    let now = ready.work.app.clock.now();
    let output = format!("{}-margin", base_view(&ready));
    let asked = NewAnalysis {
        id: Uuid::now_v7(),
        owner: ready.work.owner_id,
        subject_kind: "run",
        subject_ids: &[ready.run],
        adjustment: None,
        kind: "margin",
        parameters: &json!({}),
        seed: "7",
        output_path: &output,
    };
    let mut connection = pool.acquire().await.unwrap();
    analysis_rows::insert(&mut connection, &asked, now)
        .await
        .unwrap();
    analysis::queue_read(
        &mut connection,
        MARGIN,
        ready.run,
        None,
        &base_view(&ready),
        now,
    )
    .await
    .unwrap();
    drop(connection);
    let found = margins(pool, ready.run).await;
    assert_eq!(found.len(), 1);
    assert!(!found[0].automatic);
    assert!(jobs_of(pool, found[0].id).await.is_empty());
    ready.work.app.stop().await;
}
