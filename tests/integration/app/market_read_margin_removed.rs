use crate::limits::support::{Ready, Work};
use crate::market_read::{ask_for, asked, job_ended, run_files};
use crate::market_read_margin::{files_under, margined, ready_with};
use crate::span_days::SpanDays;
use crate::strategy_delete::gone;
use crate::sweep_job::swept;
use reqwest::Method;
use ssp_core::span::folder::TABLES_FOLDER;
use std::path::PathBuf;
use uuid::Uuid;

async fn over(work: &Work, id: Uuid) {
    for query in [
        "update jobs set status = 'done' where target->>'analysis_id' = $1::text",
        "update analyses set status = 'done' where id::text = $1::text",
    ] {
        sqlx::query(query)
            .bind(id.to_string())
            .execute(&work.app.pool)
            .await
            .unwrap();
    }
}

async fn rows(work: &Work, id: Uuid) -> i64 {
    sqlx::query_scalar("select count(*) from analyses where id = $1")
        .bind(id)
        .fetch_one(&work.app.pool)
        .await
        .unwrap()
}

async fn deleted(work: &Work, path: &str) {
    let reply = work.app.call(Method::DELETE, path, &work.owner, None).await;
    assert_eq!(reply.status, 204, "{}", reply.text);
}

async fn kept() -> (Ready, SpanDays, Uuid, PathBuf) {
    let (ready, span, id, view) = margined().await;
    over(&ready.work, id).await;
    assert!(view.is_dir());
    (ready, span, id, view)
}

async fn worked_out_by_itself(work: &Work, run: Uuid) -> Uuid {
    sqlx::query_scalar(
        "select id from analyses where kind = 'margin' and automatic and subject_ids = array[$1]",
    )
    .bind(run)
    .fetch_one(&work.app.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn removing_a_margin_takes_its_folder_whole_and_leaves_the_run_s_and_the_tables() {
    let (ready, _span, id, view) = kept().await;
    let work = &ready.work;
    let first = worked_out_by_itself(work, ready.run).await;
    deleted(work, &format!("/api/v1/analyses/{first}")).await;
    let before = run_files(&ready);
    let path = format!("/api/v1/analyses/{id}");
    let bare = work.owner.without_csrf();
    let refused = work.app.call(Method::DELETE, &path, &bare, None).await;
    assert_eq!(refused.status, 403, "{}", refused.text);
    assert!(view.is_dir());
    deleted(work, &path).await;
    assert!(!view.parent().unwrap().exists());
    assert_eq!(rows(work, id).await, 0);
    assert_eq!(run_files(&ready), before);
    let tables = work.app.data_path().join(TABLES_FOLDER);
    assert_eq!(files_under(&tables).len(), 2);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_run_s_delete_takes_its_margin() {
    let (ready, _span, id, view) = kept().await;
    deleted(&ready.work, &format!("/api/v1/runs/{}", ready.run)).await;
    assert!(!view.exists());
    assert_eq!(rows(&ready.work, id).await, 0);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_strategy_s_delete_with_its_results_takes_its_run_s_margin() {
    let (ready, _span, id, view) = kept().await;
    gone(&ready.work, ready.work.strategy).await;
    assert!(!view.exists());
    assert_eq!(rows(&ready.work, id).await, 0);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_sweep_s_delete_takes_a_trial_s_margin() {
    let span = SpanDays::new();
    let ready = ready_with(Some(&span)).await;
    let sweep = swept(&ready).await;
    let work = &ready.work;
    let trial: Uuid = sqlx::query_scalar("select id from runs where sweep_id = $1 limit 1")
        .bind(sweep)
        .fetch_one(&work.app.pool)
        .await
        .unwrap();
    let (id, read) = asked(&ask_for(work, trial, "margin").await);
    assert_eq!(job_ended(&work.app.pool, read).await.0, "done");
    over(work, id).await;
    let output: String = sqlx::query_scalar("select output_path from analyses where id = $1")
        .bind(id)
        .fetch_one(&work.app.pool)
        .await
        .unwrap();
    let folder = work.app.data_path().join(output);
    assert!(folder.join("view/margin.parquet").is_file());
    deleted(work, &format!("/api/v1/sweeps/{sweep}")).await;
    assert!(!folder.exists());
    assert_eq!(rows(work, id).await, 0);
    ready.work.app.stop().await;
}
