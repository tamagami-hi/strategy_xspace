use crate::app::{Reply, START, TestApp};
use crate::attribution_follow::settled_ready;
use crate::hold::switch_hold;
use crate::limits::support::{Ready, Work};
use reqwest::Method;
use serde_json::{Value, json};
use sqlx::PgPool;
use ssp_app::jobs::builder::run_folder;
use ssp_core::exposure::held_on::row::{HELD_ON_FILE, HeldOnRow};
use ssp_core::exposure::rows::{
    ATTRIBUTION_FILE, AttributionRecord, AttributionRow, BOOK_FILE, RECORD_FILE,
};
use ssp_core::results::json::read_json;
use ssp_core::results::table::read_table;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration as Wait;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const ANALYSES: &str = "/api/v1/analyses";
const IN_SESSION: OffsetDateTime = datetime!(2026-10-30 10:00 +05:30);
const FIVE_PERCENT: i64 = 52_500_000;
const TICK: Wait = Wait::from_millis(20);
const PATIENCE: Wait = Wait::from_secs(10);

pub(crate) async fn rate(app: &TestApp, effective_from: &str) -> i64 {
    sqlx::query_scalar(
        "insert into risk_free_rates (effective_from, rate_ppb, entered_by, entered_at) \
         select $1::date, $2, id, now() from users where role = 'admin' limit 1 returning id",
    )
    .bind(effective_from)
    .bind(FIVE_PERCENT)
    .fetch_one(&app.pool)
    .await
    .unwrap()
}

async fn ask(work: &Work, run: Uuid) -> Reply {
    ask_for(work, run, "attribution").await
}

pub(crate) async fn ask_for(work: &Work, run: Uuid, kind: &str) -> Reply {
    let body = json!({"subject_kind": "run", "subject_ids": [run], "kind": kind});
    work.app
        .call(Method::POST, ANALYSES, &work.owner, Some(body))
        .await
}

pub(crate) fn asked(reply: &Reply) -> (Uuid, Uuid) {
    assert_eq!(reply.status, 202, "{}", reply.text);
    let id = |name: &str| reply.body[name].as_str().unwrap().parse().unwrap();
    (id("analysis_id"), id("job_id"))
}

pub(crate) async fn job(pool: &PgPool, id: Uuid) -> (String, String, Option<String>) {
    sqlx::query_as("select kind, status, error from jobs where id = $1")
        .bind(id)
        .fetch_one(pool)
        .await
        .unwrap()
}

pub(crate) async fn claimed_elsewhere(pool: &PgPool, id: Uuid, now: OffsetDateTime) {
    sqlx::query(
        "update jobs set status = 'claimed', claimed_by = 'a runner not yet started', \
         lease_until = $2 where id = $1 and status = 'queued'",
    )
    .bind(id)
    .bind(now + Duration::hours(1))
    .execute(pool)
    .await
    .unwrap();
    assert_eq!(job(pool, id).await.1, "claimed");
}

pub(crate) async fn job_ended(pool: &PgPool, id: Uuid) -> (String, Option<String>) {
    let deadline = tokio::time::Instant::now() + PATIENCE;
    loop {
        let (_, status, error) = job(pool, id).await;
        if ["done", "failed", "cancelled"].contains(&status.as_str()) {
            return (status, error);
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "the job is {status}"
        );
        tokio::time::sleep(TICK).await;
    }
}

pub(crate) async fn analysis(pool: &PgPool, id: Uuid) -> (String, String, Option<Value>) {
    let found: (String, String, Option<sqlx::types::Json<Value>>) =
        sqlx::query_as("select status, output_path, summary from analyses where id = $1")
            .bind(id)
            .fetch_one(pool)
            .await
            .unwrap();
    (found.0, found.1, found.2.map(|summary| summary.0))
}

fn files_under(root: &Path, at: &Path, found: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(at).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_under(root, &path, found);
        } else {
            found.insert(
                path.strip_prefix(root).unwrap().to_path_buf(),
                fs::read(&path).unwrap(),
            );
        }
    }
}

pub(crate) fn run_files(ready: &Ready) -> BTreeMap<PathBuf, Vec<u8>> {
    let work = &ready.work;
    let folder = run_folder(work.app.data_path(), work.owner_id, ready.run);
    let mut found = BTreeMap::new();
    files_under(&folder, &folder, &mut found);
    found.retain(|path, _| {
        let beside = ["analysis/base-attribution", "analysis/base-margin"];
        !beside.iter().any(|folder| path.starts_with(folder))
    });
    found
}

#[tokio::test]
async fn an_attribution_reads_the_market_and_hands_the_worker_a_view() {
    let ready = settled_ready().await;
    let work = &ready.work;
    let row = rate(&work.app, "2026-01-01").await;
    let before = run_files(&ready);
    let (id, read) = asked(&ask(work, ready.run).await);
    assert_eq!(job(&work.app.pool, read).await.0, "market_read");
    assert_eq!(
        job_ended(&work.app.pool, read).await,
        ("done".to_string(), None)
    );
    let (status, output, _) = analysis(&work.app.pool, id).await;
    assert_eq!(status, "queued");
    assert!(output.ends_with("analysis/base-attribution"), "{output}");
    let follow: Vec<String> = sqlx::query_scalar(
        "select status from jobs where kind = 'analysis' and target->>'analysis_id' = $1",
    )
    .bind(id.to_string())
    .fetch_all(&work.app.pool)
    .await
    .unwrap();
    assert_eq!(follow, ["queued"]);
    let view = work.app.data_path().join(&output).join("view");
    let rows: Vec<AttributionRow> = read_table(&view.join(ATTRIBUTION_FILE)).unwrap();
    assert_eq!(rows.len(), 2);
    assert!(
        rows.iter()
            .all(|found| found.risk_free_rate_id == Some(row)),
        "{rows:?}"
    );
    assert!(view.join(BOOK_FILE).is_file());
    assert!(view.join(HELD_ON_FILE).is_file());
    let held: Vec<HeldOnRow> = read_table(&view.join(HELD_ON_FILE)).unwrap();
    assert_eq!(held, []);
    let record: AttributionRecord = read_json(&view.join(RECORD_FILE)).unwrap();
    assert_eq!(record.risk_free_rates[0].id, row);
    for name in ["view.json", "daily.parquet", "trades.parquet"] {
        assert!(view.join(name).is_file(), "{name}");
    }
    assert_eq!(run_files(&ready), before);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_table_with_no_rate_reads_unknown_and_the_job_still_ends() {
    let ready = settled_ready().await;
    let work = &ready.work;
    let (id, read) = asked(&ask(work, ready.run).await);
    assert_eq!(job_ended(&work.app.pool, read).await.0, "done");
    let (status, output, _) = analysis(&work.app.pool, id).await;
    assert_eq!(status, "queued");
    let view = work.app.data_path().join(&output).join("view");
    let rows: Vec<AttributionRow> = read_table(&view.join(ATTRIBUTION_FILE)).unwrap();
    assert!(!rows.is_empty());
    assert!(
        rows.iter()
            .all(|row| row.unknown.as_deref() == Some("no_risk_free_rate"))
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_view_it_cannot_read_ends_the_job_and_the_analysis() {
    let ready = settled_ready().await;
    let work = &ready.work;
    let folder = run_folder(work.app.data_path(), work.owner_id, ready.run);
    fs::remove_file(folder.join("trades.parquet")).unwrap();
    let (id, read) = asked(&ask(work, ready.run).await);
    let (status, error) = job_ended(&work.app.pool, read).await;
    assert_eq!(status, "failed");
    let (status, _, summary) = analysis(&work.app.pool, id).await;
    assert_eq!(status, "failed");
    assert_eq!(summary.unwrap()["error"], error.unwrap());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn asking_again_replaces_the_files_and_a_second_while_it_waits_is_refused() {
    let ready = settled_ready().await;
    let work = &ready.work;
    rate(&work.app, "2026-01-01").await;
    let (first, read) = asked(&ask(work, ready.run).await);
    job_ended(&work.app.pool, read).await;
    assert_eq!(ask(work, ready.run).await.status, 409);
    sqlx::query("update analyses set status = 'done' where id = $1")
        .bind(first)
        .execute(&work.app.pool)
        .await
        .unwrap();
    let (second, read) = asked(&ask(work, ready.run).await);
    assert_eq!(job_ended(&work.app.pool, read).await.0, "done");
    assert_ne!(first, second);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_sweep_or_a_comparison_has_no_attribution_and_a_stranger_cannot_ask() {
    let ready = settled_ready().await;
    let work = &ready.work;
    for (subject, ids) in [
        ("sweep", json!([ready.run])),
        ("compare", json!([ready.run, Uuid::now_v7()])),
    ] {
        let body = json!({"subject_kind": subject, "subject_ids": ids, "kind": "attribution"});
        let reply = work
            .app
            .call(Method::POST, ANALYSES, &work.owner, Some(body))
            .await;
        assert_eq!(reply.status, 400, "{subject}: {}", reply.text);
    }
    let stranger = work.app.user(&work.admin, "stranger").await;
    let body = json!({"subject_kind": "run", "subject_ids": [ready.run], "kind": "attribution"});
    let reply = work
        .app
        .call(Method::POST, ANALYSES, &stranger, Some(body))
        .await;
    assert_eq!(reply.status, 404, "{}", reply.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_grantee_reads_the_attribution_of_a_shared_run() {
    let ready = settled_ready().await;
    let work = &ready.work;
    let grace = work.app.user(&work.admin, "grace").await;
    let share = format!("/api/v1/runs/{}/shares", ready.run);
    let body = json!({"grantee_username": "grace"});
    let shared = work
        .app
        .call(Method::POST, &share, &work.owner, Some(body))
        .await;
    assert_eq!(shared.status, 201, "{}", shared.text);
    let (id, read) = asked(&ask(work, ready.run).await);
    job_ended(&work.app.pool, read).await;
    let path = format!("{ANALYSES}/{id}");
    let found = work.app.call(Method::GET, &path, &grace, None).await;
    assert_eq!(found.status, 200, "{}", found.text);
    assert_eq!(found.body["kind"], "attribution");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_a_run_s_delete_takes_a_queued_read_and_the_folder_with_it() {
    let ready = settled_ready().await;
    let work = &ready.work;
    switch_hold(&work.app.pool, true).await;
    work.app.clock.advance(IN_SESSION - START);
    let (id, read) = asked(&ask(work, ready.run).await);
    let (_, status, _) = job(&work.app.pool, read).await;
    assert_eq!(status, "queued");
    let path = format!("/api/v1/runs/{}", ready.run);
    let reply = work
        .app
        .call(Method::DELETE, &path, &work.owner, None)
        .await;
    assert_eq!(reply.status, 204, "{}", reply.text);
    let (_, status, _) = job(&work.app.pool, read).await;
    assert_eq!(status, "cancelled");
    let left: i64 = sqlx::query_scalar("select count(*) from analyses where id = $1")
        .bind(id)
        .fetch_one(&work.app.pool)
        .await
        .unwrap();
    assert_eq!(left, 0);
    assert!(!run_folder(work.app.data_path(), work.owner_id, ready.run).exists());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_asked_in_the_session_it_waits_for_the_close_and_says_so() {
    let ready = settled_ready().await;
    let work = &ready.work;
    switch_hold(&work.app.pool, true).await;
    rate(&work.app, "2026-01-01").await;
    work.app.clock.advance(IN_SESSION - START);
    let reply = ask(work, ready.run).await;
    let (_, read) = asked(&reply);
    assert!(reply.body["starts_after_ts"].is_i64(), "{}", reply.text);
    tokio::time::sleep(TICK * 10).await;
    assert_eq!(job(&work.app.pool, read).await.1, "queued");
    work.app.clock.advance(Duration::hours(7));
    assert_eq!(job_ended(&work.app.pool, read).await.0, "done");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_an_admin_cancel_of_a_queued_read_ends_its_analysis() {
    let ready = settled_ready().await;
    let work = &ready.work;
    switch_hold(&work.app.pool, true).await;
    work.app.clock.advance(IN_SESSION - START);
    let (id, read) = asked(&ask(work, ready.run).await);
    let path = format!("/api/v1/admin/jobs/{read}/cancel");
    let reply = work.app.call(Method::POST, &path, &work.admin, None).await;
    assert!(reply.status < 300, "{}", reply.text);
    assert_eq!(reply.body["cancelled"], true, "{}", reply.text);
    assert_eq!(analysis(&work.app.pool, id).await.0, "cancelled");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_an_admin_cancel_of_a_read_claimed_but_not_started_ends_it_at_once() {
    let ready = settled_ready().await;
    let work = &ready.work;
    switch_hold(&work.app.pool, true).await;
    work.app.clock.advance(IN_SESSION - START);
    let (id, read) = asked(&ask(work, ready.run).await);
    claimed_elsewhere(&work.app.pool, read, IN_SESSION).await;
    let path = format!("/api/v1/admin/jobs/{read}/cancel");
    let reply = work.app.call(Method::POST, &path, &work.admin, None).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    assert_eq!(reply.body["cancelled"], true, "{}", reply.text);
    assert_eq!(job(&work.app.pool, read).await.1, "cancelled");
    assert_eq!(analysis(&work.app.pool, id).await.0, "cancelled");
    ready.work.app.stop().await;
}
