use crate::limits::support::{Ready, ready};
use crate::market_read::{analysis, job_ended};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::results::SSP_SCHEMA;
use std::fs;
use std::path::PathBuf;
use uuid::Uuid;

const KINDS: [&str; 2] = ["margin", "a_later_kind"];
const ANALYSES: &str = "/api/v1/analyses";

fn folder_of(ready: &Ready, kind: &str) -> (String, PathBuf) {
    let work = &ready.work;
    let run = run_folder(std::path::Path::new(""), work.owner_id, ready.run);
    let relative = run.join("analysis").join(format!("base-{kind}"));
    let whole = work.app.data_path().join(&relative);
    (relative.to_string_lossy().into_owned(), whole)
}

async fn left_by_a_later_release(ready: &Ready, kind: &str, status: &str) -> (Uuid, PathBuf) {
    let id = Uuid::now_v7();
    let (output, folder) = folder_of(ready, kind);
    sqlx::query(
        "insert into analyses (id, owner_id, subject_kind, subject_ids, kind, automatic, \
         parameters, seed, status, output_path, created_at) values ($1, $2, 'run', array[$3], \
         $4, false, '{}', 1, $5, $6, now())",
    )
    .bind(id)
    .bind(ready.work.owner_id)
    .bind(ready.run)
    .bind(kind)
    .bind(status)
    .bind(output)
    .execute(&ready.work.app.pool)
    .await
    .unwrap();
    fs::create_dir_all(folder.join("view")).unwrap();
    fs::write(folder.join("view/margin.parquet"), "a later release's").unwrap();
    (id, folder)
}

fn report_written(folder: &std::path::Path, id: Uuid) {
    fs::remove_dir_all(folder.join("view")).unwrap();
    fs::create_dir_all(folder.join("figures")).unwrap();
    for (name, body) in [
        (
            "manifest.json",
            json!({"analysis_id": id, "ssp_schema": SSP_SCHEMA}),
        ),
        (
            "report.json",
            json!({
                "status": "complete", "items": {}, "failed": [], "missing": {},
                "figures": ["margin_stack"], "tables": [], "ssp_schema": SSP_SCHEMA,
            }),
        ),
        (
            "figures/margin_stack.json",
            json!({"data": [{"type": "bar"}], "ssp_schema": SSP_SCHEMA}),
        ),
    ] {
        fs::write(folder.join(name), body.to_string()).unwrap();
    }
}

async fn read(ready: &Ready, path: &str) -> Value {
    let work = &ready.work;
    let reply = work.app.call(Method::GET, path, &work.owner, None).await;
    assert_eq!(reply.status, 200, "{path}: {}", reply.text);
    reply.body
}

async fn deleted(ready: &Ready, path: &str) {
    let work = &ready.work;
    let reply = work.app.call(Method::DELETE, path, &work.owner, None).await;
    assert_eq!(reply.status, 204, "{path}: {}", reply.text);
}

#[tokio::test]
async fn a_finished_analysis_of_a_kind_a_release_does_not_know_lists_reads_and_goes() {
    let ready = ready().await;
    for kind in KINDS {
        let (id, folder) = left_by_a_later_release(&ready, kind, "done").await;
        report_written(&folder, id);
        let summary = json!({
            "status": "complete", "failed": [], "figures": ["margin_stack"], "tables": [],
        });
        sqlx::query("update analyses set summary = $2 where id = $1")
            .bind(id)
            .bind(sqlx::types::Json(summary))
            .execute(&ready.work.app.pool)
            .await
            .unwrap();
        for path in [ANALYSES.to_string(), format!("/api/v1/runs/{}", ready.run)] {
            let found = read(&ready, &path).await.to_string();
            assert!(found.contains(&id.to_string()), "{kind} {path}: {found}");
        }
        let path = format!("{ANALYSES}/{id}");
        assert_eq!(read(&ready, &path).await["kind"], kind);
        read(&ready, &format!("{path}/report")).await;
        read(&ready, &format!("{path}/figures/margin_stack")).await;
        deleted(&ready, &path).await;
        assert!(!folder.exists(), "{kind}");
    }
    ready.work.app.stop().await;
}

#[tokio::test]
async fn one_with_only_its_view_goes_and_its_run_s_delete_takes_what_is_left() {
    let ready = crate::attribution_follow::settled_ready().await;
    for kind in KINDS {
        let (id, _) = left_by_a_later_release(&ready, kind, "failed").await;
        deleted(&ready, &format!("{ANALYSES}/{id}")).await;
        left_by_a_later_release(&ready, kind, "failed").await;
    }
    let run = run_folder(ready.work.app.data_path(), ready.work.owner_id, ready.run);
    deleted(&ready, &format!("/api/v1/runs/{}", ready.run)).await;
    assert!(!run.exists());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_queued_read_of_a_kind_a_release_does_not_know_ends_failed_and_says_so() {
    let ready = ready().await;
    for kind in KINDS {
        let (id, _) = left_by_a_later_release(&ready, kind, "queued").await;
        let job = Uuid::now_v7();
        sqlx::query(
            "insert into jobs (id, owner_id, kind, target, status, created_at) \
             values ($1, $2, 'market_read', $3, 'queued', now())",
        )
        .bind(job)
        .bind(ready.work.owner_id)
        .bind(sqlx::types::Json(json!({"analysis_id": id})))
        .execute(&ready.work.app.pool)
        .await
        .unwrap();
        let (status, error) = job_ended(&ready.work.app.pool, job).await;
        assert_eq!(status, "failed", "{kind}");
        assert!(error.is_some(), "{kind}");
        assert_eq!(
            analysis(&ready.work.app.pool, id).await.0,
            "failed",
            "{kind}"
        );
    }
    ready.work.app.stop().await;
}
