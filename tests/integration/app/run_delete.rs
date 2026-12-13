use crate::attribution_follow::{settled, settled_ready};
use crate::limits::support::{Ready, Work, adjustment, create, queued, send};
use reqwest::Method;
use serde_json::json;
use ssp_app::jobs::builder::run_folder;
use std::path::PathBuf;
use uuid::Uuid;

fn path(run: Uuid) -> String {
    format!("/api/v1/runs/{run}")
}

async fn count(work: &Work, query: &'static str, run: Uuid) -> i64 {
    sqlx::query_scalar(query)
        .bind(run)
        .fetch_one(&work.app.pool)
        .await
        .unwrap()
}

async fn delete(work: &Work, run: Uuid) -> crate::app::Reply {
    let path = path(run);
    work.app
        .call(Method::DELETE, &path, &work.owner, None)
        .await
}

async fn shared(ready: &Ready) {
    let work = &ready.work;
    let grace = work.app.user(&work.admin, "grace").await;
    drop(grace);
    let path = format!("/api/v1/runs/{}/shares", ready.run);
    let body = json!({"grantee_username": "grace"});
    let reply = work
        .app
        .call(Method::POST, &path, &work.owner, Some(body))
        .await;
    assert_eq!(reply.status, 201, "{}", reply.text);
}

#[tokio::test]
async fn a_deleted_run_takes_its_rows_and_folder_and_leaves_its_trials_readable() {
    let ready = settled_ready().await;
    let (work, run) = (&ready.work, ready.run);
    assert_eq!(send(adjustment(&ready, &work.owner, 1)).await.status, 201);
    settled(&work.app.pool, run).await;
    shared(&ready).await;
    let folder = run_folder(work.app.data_path(), work.owner_id, run);
    assert!(folder.is_dir());
    let family: i64 = sqlx::query_scalar(
        "select coalesce(sum(trials_total), 0)::bigint from family_trial_counts",
    )
    .fetch_one(&work.app.pool)
    .await
    .unwrap();
    assert!(family >= 2);
    let deleted = delete(work, run).await;
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    let gone = work
        .app
        .call(Method::GET, &path(run), &work.owner, None)
        .await;
    assert_eq!(gone.status, 404, "{}", gone.text);
    for query in [
        "select count(*) from runs where id = $1",
        "select count(*) from shares where run_id = $1",
        "select count(*) from run_adjustments where run_id = $1",
        "select count(*) from analyses where $1 = any(subject_ids)",
    ] {
        assert_eq!(count(work, query, run).await, 0, "{query}");
    }
    assert!(!folder.exists());
    let left = work
        .app
        .data_path()
        .join(format!("users/{}/.deleted", work.owner_id));
    assert_eq!(std::fs::read_dir(left).unwrap().count(), 0);
    let paths: Vec<String> =
        sqlx::query_scalar("select daily_path from trial_ledger where run_id = $1")
            .bind(run)
            .fetch_all(&work.app.pool)
            .await
            .unwrap();
    assert_eq!(paths.len(), 2);
    for kept in paths {
        assert!(kept.contains("/trials/"), "{kept}");
        assert!(work.app.data_path().join(&kept).is_file(), "{kept}");
    }
    let after: i64 = sqlx::query_scalar(
        "select coalesce(sum(trials_total), 0)::bigint from family_trial_counts",
    )
    .fetch_one(&work.app.pool)
    .await
    .unwrap();
    assert_eq!(after, family);
    let stored: bool =
        sqlx::query_scalar("select storage_bytes = 0 from user_storage where owner_id = $1")
            .bind(work.owner_id)
            .fetch_one(&work.app.pool)
            .await
            .unwrap();
    assert!(stored);
    let waiting: i64 = sqlx::query_scalar(
        "select count(*) from jobs where kind = 'analysis' and status = 'queued'",
    )
    .fetch_one(&work.app.pool)
    .await
    .unwrap();
    assert_eq!(waiting, 0);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_run_still_going_is_not_deleted() {
    let work = queued().await;
    let created = create(&work, &work.owner).await;
    let run: Uuid = created.body["run_id"].as_str().unwrap().parse().unwrap();
    let refused = delete(&work, run).await;
    assert_eq!(refused.status, 409, "{}", refused.text);
    assert_eq!(refused.body["error"]["code"], "conflict");
    assert_eq!(
        count(&work, "select count(*) from runs where id = $1", run).await,
        1
    );
    work.app.stop().await;
}

async fn refused(ready: &Ready) {
    let reply = delete(&ready.work, ready.run).await;
    assert_eq!(reply.status, 409, "{}", reply.text);
    let folder = run_folder(ready.work.app.data_path(), ready.work.owner_id, ready.run);
    assert!(folder.is_dir());
}

pub async fn analysis(work: &Work, owner: Uuid, kind: &str, run: Uuid) -> PathBuf {
    let id = Uuid::now_v7();
    let output = format!("users/{owner}/analyses/{id}");
    sqlx::query(
        "insert into analyses (id, owner_id, subject_kind, subject_ids, kind, automatic, \
         parameters, seed, status, output_path) values ($1, $2, $3, array[$4]::uuid[], \
         'full', false, '{}', 1, 'done', $5)",
    )
    .bind(id)
    .bind(owner)
    .bind(kind)
    .bind(run)
    .bind(&output)
    .execute(&work.app.pool)
    .await
    .unwrap();
    let folder = work.app.data_path().join(output);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

#[tokio::test]
async fn the_owner_s_requested_analyses_and_comparisons_go_with_the_run() {
    let ready = settled_ready().await;
    let (work, run) = (&ready.work, ready.run);
    let compared = analysis(work, work.owner_id, "compare", run).await;
    analysis(work, work.owner_id, "run", run).await;
    let deleted = delete(work, run).await;
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    let citing = "select count(*) from analyses where $1 = any(subject_ids)";
    assert_eq!(count(work, citing, run).await, 0);
    assert!(!compared.exists());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn another_user_s_comparison_keeps_the_run_and_says_what_lifts_it() {
    let ready = settled_ready().await;
    let (work, run) = (&ready.work, ready.run);
    drop(work.app.user(&work.admin, "grace").await);
    let grace: Uuid = sqlx::query_scalar("select id from users where username = 'grace'")
        .fetch_one(&work.app.pool)
        .await
        .unwrap();
    let compared = analysis(work, grace, "compare", run).await;
    let reply = delete(work, run).await;
    assert_eq!(reply.status, 409, "{}", reply.text);
    assert_eq!(reply.body["error"]["code"], "conflict");
    assert_eq!(
        reply.body["error"]["message"],
        "another user's comparison cites this run: it goes when they delete their own run"
    );
    let theirs = "select count(*) from analyses where $1 = any(subject_ids) \
                  and subject_kind = 'compare'";
    assert_eq!(count(work, theirs, run).await, 1);
    assert!(compared.is_dir());
    assert!(run_folder(work.app.data_path(), work.owner_id, run).is_dir());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn its_own_analysis_running_keeps_the_run_until_it_ends() {
    let ready = settled_ready().await;
    let work = &ready.work;
    sqlx::query("update jobs set status = 'running' where kind = 'analysis'")
        .execute(&work.app.pool)
        .await
        .unwrap();
    refused(&ready).await;
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_spent_hold_out_keeps_its_run() {
    let ready = settled_ready().await;
    let work = &ready.work;
    sqlx::query(
        "insert into holdouts (id, owner_id, strategy_id, from_date, to_date, locked_at, \
         spent_at, spent_run_id) values ($1, $2, $3, '2026-10-01', '2026-10-29', now(), now(), $4)",
    )
    .bind(Uuid::now_v7())
    .bind(work.owner_id)
    .bind(work.strategy)
    .bind(ready.run)
    .execute(&work.app.pool)
    .await
    .unwrap();
    refused(&ready).await;
    ready.work.app.stop().await;
}
