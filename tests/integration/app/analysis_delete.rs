use crate::analyses::{ask, base_folder, base_of, ended, finished, get};
use crate::app::{Reply, START};
use crate::attribution_follow::{automatic_of, settled_ready};
use crate::hold::switch_hold;
use crate::limits::support::{Ready, adjustment, ready, send};
use crate::market_read::{ask_for, asked, claimed_elsewhere, job, run_files};
use crate::run_delete::analysis;
use crate::sweep_job::swept;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::sweep::sweep_folder;
use ssp_core::results::SSP_SCHEMA;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

pub const ANALYSES: &str = "/api/v1/analyses";
const IN_SESSION: OffsetDateTime = datetime!(2026-10-30 10:00 +05:30);

pub async fn delete(ready: &Ready, id: Uuid) -> Reply {
    let work = &ready.work;
    let path = format!("{ANALYSES}/{id}");
    work.app
        .call(Method::DELETE, &path, &work.owner, None)
        .await
}

async fn gone(ready: &Ready, id: Uuid) {
    let deleted = delete(ready, id).await;
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    assert_eq!(rows(ready, id).await, 0);
    let read = get(ready, &format!("{ANALYSES}/{id}")).await;
    assert_eq!(read.status, 404, "{}", read.text);
    let moved = format!("users/{}/.deleted", ready.work.owner_id);
    let moved = ready.work.app.data_path().join(moved);
    assert!(!moved.exists() || names_in(&moved).is_empty());
}

pub async fn rows(ready: &Ready, id: Uuid) -> i64 {
    sqlx::query_scalar("select count(*) from analyses where id = $1")
        .bind(id)
        .fetch_one(&ready.work.app.pool)
        .await
        .unwrap()
}

async fn counted(ready: &Ready, id: Uuid) -> Option<i64> {
    sqlx::query_scalar("select results_bytes from analyses where id = $1")
        .bind(id)
        .fetch_one(&ready.work.app.pool)
        .await
        .unwrap()
}

async fn set_jobs(ready: &Ready, id: Uuid, kind: &str, status: &str) {
    sqlx::query("update jobs set kind = $2, status = $3 where target->>'analysis_id' = $1")
        .bind(id.to_string())
        .bind(kind)
        .bind(status)
        .execute(&ready.work.app.pool)
        .await
        .unwrap();
}

async fn jobs_of(ready: &Ready, id: Uuid) -> Vec<(String, Option<String>)> {
    sqlx::query_as(
        "select status, last_reason from jobs where target->>'analysis_id' = $1 order by id",
    )
    .bind(id.to_string())
    .fetch_all(&ready.work.app.pool)
    .await
    .unwrap()
}

fn cancelled() -> Vec<(String, Option<String>)> {
    vec![("cancelled".into(), Some("analysis_deleted".into()))]
}

pub fn names_in(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn beside_the_view(files: &BTreeMap<PathBuf, Vec<u8>>) -> i64 {
    files
        .iter()
        .filter(|(path, _)| path.starts_with("analysis/base"))
        .filter(|(path, _)| !path.starts_with("analysis/base/view"))
        .map(|(_, bytes)| bytes.len() as i64)
        .sum()
}

pub async fn another(ready: &Ready) -> (Uuid, Uuid) {
    let body = json!({"subject_kind": "run", "subject_ids": [ready.run], "kind": "regimes"});
    asked(&ask(ready, body).await)
}

pub async fn done_base(ready: &Ready) -> Uuid {
    let id = base_of(&ready.work, ready.run).await;
    ended(ready, id).await;
    finished(ready, id);
    id
}

#[tokio::test]
async fn a_deleted_analysis_takes_its_row_and_outputs_and_leaves_the_run_and_its_view() {
    let ready = ready().await;
    let id = base_of(&ready.work, ready.run).await;
    ended(&ready, id).await;
    let before = run_files(&ready);
    finished(&ready, id);
    assert_ne!(run_files(&ready), before);
    gone(&ready, id).await;
    assert_eq!(run_files(&ready), before);
    assert_eq!(names_in(&base_folder(&ready)), ["view"]);
    assert_eq!(jobs_of(&ready, id).await, cancelled());
    let run = get(&ready, &format!("/api/v1/runs/{}", ready.run)).await;
    let left: Vec<&Value> = run.body["analyses"]
        .as_array()
        .unwrap()
        .iter()
        .map(|each| &each["kind"])
        .collect();
    assert_eq!(left, [&json!("attribution")], "{}", run.text);
    let metrics = get(&ready, &format!("/api/v1/runs/{}/metrics", ready.run)).await;
    assert_eq!(metrics.status, 200, "{}", metrics.text);
    let counted: (i64, bool) = sqlx::query_as(
        "select (select coalesce(sum(results_bytes), 0)::bigint from analyses), storage_known \
         from user_storage where owner_id = $1",
    )
    .bind(ready.work.owner_id)
    .fetch_one(&ready.work.app.pool)
    .await
    .unwrap();
    assert_eq!(counted, (0, true));
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_replaced_analysis_goes_without_touching_the_newer_one_s_outputs() {
    let ready = ready().await;
    let base = done_base(&ready).await;
    let (newer, _) = another(&ready).await;
    finished(&ready, newer);
    ended(&ready, newer).await;
    let before = run_files(&ready);
    gone(&ready, base).await;
    assert_eq!(run_files(&ready), before);
    let report = get(&ready, &format!("{ANALYSES}/{newer}/report")).await;
    assert_eq!(report.status, 200, "{}", report.text);
    assert_eq!(counted(&ready, newer).await, Some(9));
    assert_eq!(jobs_of(&ready, newer).await, [("queued".into(), None)]);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_newer_analysis_deleted_before_it_starts_leaves_the_older_one_s_outputs_counted() {
    let ready = ready().await;
    let base = done_base(&ready).await;
    let (newer, _) = another(&ready).await;
    assert_eq!(counted(&ready, base).await, Some(0));
    let before = run_files(&ready);
    gone(&ready, newer).await;
    assert_eq!(jobs_of(&ready, newer).await, cancelled());
    assert_eq!(run_files(&ready), before);
    assert_eq!(counted(&ready, base).await, Some(beside_the_view(&before)));
    let report = get(&ready, &format!("{ANALYSES}/{base}/report")).await;
    assert_eq!(report.status, 200, "{}", report.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn outputs_a_cancelled_analysis_counted_are_counted_by_nobody_once_they_go() {
    let ready = ready().await;
    let base = done_base(&ready).await;
    let (newer, queued) = another(&ready).await;
    let work = &ready.work;
    let path = format!("/api/v1/admin/jobs/{queued}/cancel");
    let stopped = work.app.call(Method::POST, &path, &work.admin, None).await;
    assert_eq!(stopped.status, 202, "{}", stopped.text);
    let outputs = beside_the_view(&run_files(&ready));
    assert_eq!(counted(&ready, newer).await, Some(outputs));
    gone(&ready, base).await;
    assert_eq!(names_in(&base_folder(&ready)), ["view"]);
    assert_eq!(counted(&ready, newer).await, Some(0));
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_claimed_or_running_analysis_stays_and_says_to_wait() {
    let ready = ready().await;
    let id = done_base(&ready).await;
    let before = run_files(&ready);
    for kind in ["analysis", "market_read"] {
        for status in ["claimed", "running"] {
            set_jobs(&ready, id, kind, status).await;
            let refused = delete(&ready, id).await;
            assert_eq!(refused.status, 409, "{kind} {status}: {}", refused.text);
            let error = &refused.body["error"];
            assert_eq!(error["code"], "conflict");
            assert_eq!(error["message"], "the analysis is running: wait for it");
            assert_eq!(rows(&ready, id).await, 1);
            assert_eq!(jobs_of(&ready, id).await, [(status.to_string(), None)]);
        }
    }
    assert_eq!(run_files(&ready), before);
    set_jobs(&ready, id, "analysis", "done").await;
    gone(&ready, id).await;
    assert_eq!(jobs_of(&ready, id).await, [("done".to_string(), None)]);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn nobody_but_the_owner_deletes_an_analysis() {
    let ready = ready().await;
    let work = &ready.work;
    let id = done_base(&ready).await;
    let before = run_files(&ready);
    let grace = work.app.user(&work.admin, "grace").await;
    let bob = work.app.user(&work.admin, "bob").await;
    let shares = format!("/api/v1/runs/{}/shares", ready.run);
    let body = json!({"grantee_username": "grace"});
    let shared = work
        .app
        .call(Method::POST, &shares, &work.owner, Some(body))
        .await;
    assert_eq!(shared.status, 201, "{}", shared.text);
    let path = format!("{ANALYSES}/{id}");
    for (who, auth) in [("grace", &grace), ("bob", &bob), ("admin", &work.admin)] {
        let reply = work.app.call(Method::DELETE, &path, auth, None).await;
        assert_eq!(reply.status, 404, "{who}: {}", reply.text);
        assert_eq!(reply.body["error"]["code"], "not_found", "{who}");
    }
    let unknown = delete(&ready, Uuid::now_v7()).await;
    assert_eq!(unknown.status, 404, "{}", unknown.text);
    assert_eq!(rows(&ready, id).await, 1);
    assert_eq!(jobs_of(&ready, id).await, [("queued".to_string(), None)]);
    assert_eq!(run_files(&ready), before);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_comparison_takes_its_own_folder_whole_and_leaves_the_run() {
    let ready = ready().await;
    let work = &ready.work;
    let folder = analysis(work, work.owner_id, "compare", ready.run).await;
    let id: Uuid = folder
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    fs::create_dir_all(folder.join("view")).unwrap();
    fs::write(folder.join("report.json"), "{}").unwrap();
    let before = run_files(&ready);
    gone(&ready, id).await;
    assert!(!folder.exists());
    assert_eq!(run_files(&ready), before);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_failed_analysis_takes_what_it_wrote_before_it_stopped() {
    let ready = ready().await;
    let id = base_of(&ready.work, ready.run).await;
    ended(&ready, id).await;
    let before = run_files(&ready);
    let folder = base_folder(&ready);
    let started = json!({"analysis_id": id, "ssp_schema": SSP_SCHEMA});
    fs::write(folder.join("job.json"), started.to_string()).unwrap();
    fs::create_dir_all(folder.join("tables")).unwrap();
    fs::write(folder.join("tables/days.parquet"), "half").unwrap();
    gone(&ready, id).await;
    assert_eq!(run_files(&ready), before);
    assert_eq!(names_in(&folder), ["view"]);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn an_analysis_whose_outputs_cannot_be_moved_still_goes_and_leaves_them() {
    let ready = ready().await;
    let id = done_base(&ready).await;
    let before = run_files(&ready);
    let blocked = format!("users/{}/.deleted", ready.work.owner_id);
    fs::write(ready.work.app.data_path().join(blocked), "a file").unwrap();
    let deleted = delete(&ready, id).await;
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    assert_eq!(rows(&ready, id).await, 0);
    assert_eq!(run_files(&ready), before);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_a_queued_market_read_goes_with_its_analysis_and_its_folder_whole() {
    let ready = settled_ready().await;
    let work = &ready.work;
    gone(&ready, automatic_of(&work.app.pool, ready.run).await).await;
    switch_hold(&work.app.pool, true).await;
    work.app.clock.advance(IN_SESSION - START);
    let (id, read) = asked(&ask_for(work, ready.run, "attribution").await);
    let folder = base_folder(&ready).with_file_name("base-attribution");
    fs::create_dir_all(folder.join("view")).unwrap();
    fs::write(folder.join("view/book.parquet"), "an earlier read's").unwrap();
    let before = run_files(&ready);
    claimed_elsewhere(&work.app.pool, read, IN_SESSION).await;
    assert_eq!(delete(&ready, id).await.status, 409);
    set_jobs(&ready, id, "market_read", "queued").await;
    gone(&ready, id).await;
    assert_eq!(job(&work.app.pool, read).await.1, "cancelled");
    assert!(!folder.exists());
    assert_eq!(run_files(&ready), before);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_a_market_read_s_folder_two_analyses_share_keeps_its_view() {
    let ready = settled_ready().await;
    let work = &ready.work;
    switch_hold(&work.app.pool, true).await;
    work.app.clock.advance(IN_SESSION - START);
    let (older, _) = asked(&ask_for(work, ready.run, "attribution").await);
    ended(&ready, older).await;
    let (newer, _) = asked(&ask_for(work, ready.run, "attribution").await);
    let folder = base_folder(&ready).with_file_name("base-attribution");
    fs::create_dir_all(folder.join("view")).unwrap();
    let written = json!({"analysis_id": older, "ssp_schema": SSP_SCHEMA});
    fs::write(folder.join("manifest.json"), written.to_string()).unwrap();
    gone(&ready, older).await;
    assert_eq!(names_in(&folder), ["view"]);
    assert_eq!(rows(&ready, newer).await, 1);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn an_adjustment_whose_analysis_goes_reads_without_one() {
    let ready = ready().await;
    let work = &ready.work;
    let applied = send(adjustment(&ready, &work.owner, 1)).await;
    assert_eq!(applied.status, 201, "{}", applied.text);
    let id: Uuid = applied.body["analysis_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    gone(&ready, id).await;
    let path = format!("/api/v1/runs/{}/adjustments", ready.run);
    let listed = get(&ready, &path).await;
    let item = &listed.body["items"][0];
    assert_eq!(item["analysis_status"], Value::Null, "{}", listed.text);
    let again = send(adjustment(&ready, &work.owner, 1)).await;
    assert_eq!(again.status, 200, "{}", again.text);
    assert_eq!(again.body["analysis_id"], Value::Null, "{}", again.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_sweep_s_analysis_goes_and_the_sweep_keeps_its_view() {
    let ready = ready().await;
    let work = &ready.work;
    let sweep = swept(&ready).await;
    let id = base_of(work, sweep).await;
    let folder = sweep_folder(work.app.data_path(), work.owner_id, sweep).join("analysis/base");
    let kept = names_in(&folder.join("view"));
    assert!(!kept.is_empty());
    let written = json!({"analysis_id": id, "ssp_schema": SSP_SCHEMA});
    fs::write(folder.join("manifest.json"), written.to_string()).unwrap();
    gone(&ready, id).await;
    assert_eq!(names_in(&folder), ["view"]);
    assert_eq!(names_in(&folder.join("view")), kept);
    let read = get(&ready, &format!("/api/v1/sweeps/{sweep}")).await;
    assert_eq!(read.status, 200, "{}", read.text);
    assert_eq!(read.body["analysis_id"], Value::Null, "{}", read.text);
    ready.work.app.stop().await;
}
