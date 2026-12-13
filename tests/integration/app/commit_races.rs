use crate::app::{Auth, TestApp};
use crate::attribution_follow::settled_ready;
use crate::limits::support::ready;
use crate::runs::RUNS;
use crate::sweep_job::status_of;
use crate::sweeps::{grid_body, post};
use reqwest::Method;
use serde_json::json;
use sqlx::postgres::PgPoolOptions;
use sqlx::{AssertSqlSafe, PgPool, Postgres, Transaction};
use ssp_app::jobs::builder::run_folder;
use std::time::Duration as Wait;
use uuid::Uuid;

pub const AT_COMMIT: &str = "deferrable initially deferred";
pub const AT_THE_GATE: &str = "select exists (select 1 from pg_locks where locktype = 'advisory' \
    and classid = 0 and objid = 74601 and objsubid = 1 and not granted and database = \
    (select oid from pg_database where datname = current_database()))";
pub const BEHIND_A_ROW: &str = "select exists (select 1 from pg_stat_activity where datname = \
    current_database() and wait_event_type = 'Lock' \
    and wait_event in ('transactionid', 'tuple'))";

pub async fn watcher(app: &TestApp) -> PgPool {
    let pool = PgPoolOptions::new().max_connections(4);
    pool.connect(app.database_url()).await.unwrap()
}

pub async fn gate_on(pool: &PgPool, event: &str, timing: &str) -> Transaction<'static, Postgres> {
    sqlx::raw_sql(AssertSqlSafe(format!(
        "create function a_gate() returns trigger language plpgsql as $$ begin \
         perform pg_advisory_xact_lock_shared(74601); return null; end $$; \
         create constraint trigger a_gate after {event} {timing} \
         for each row execute function a_gate()"
    )))
    .execute(pool)
    .await
    .unwrap();
    let mut gate = pool.begin().await.unwrap();
    sqlx::query("select pg_advisory_xact_lock(74601)")
        .execute(&mut *gate)
        .await
        .unwrap();
    gate
}

pub async fn closed_gate(pool: &PgPool, timing: &str) -> Transaction<'static, Postgres> {
    gate_on(pool, "insert on trial_ledger", timing).await
}

pub async fn refused_at_commit(pool: &PgPool, event: &str) {
    sqlx::raw_sql(AssertSqlSafe(format!(
        "create function refused() returns trigger language plpgsql as $$ begin \
         raise exception 'deliberate commit failure'; end $$; \
         create constraint trigger refused after {event} {AT_COMMIT} \
         for each row execute function refused()"
    )))
    .execute(pool)
    .await
    .unwrap();
}

pub async fn until(pool: &PgPool, question: &'static str) {
    let seen = tokio::time::timeout(Wait::from_secs(20), async {
        while !sqlx::query_scalar::<_, bool>(question)
            .fetch_one(pool)
            .await
            .unwrap()
        {
            tokio::time::sleep(Wait::from_millis(10)).await;
        }
    });
    assert!(seen.await.is_ok(), "never so: {question}");
}

pub async fn sweep_of(app: &TestApp, auth: &Auth, strategy: Uuid) -> Uuid {
    let reply = post(app, auth, grid_body(strategy)).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    reply.body["sweep_id"].as_str().unwrap().parse().unwrap()
}

#[tokio::test]
async fn a_cancel_during_a_trial_s_commit_keeps_the_folder_its_row_counts() {
    let ready = ready().await;
    let work = &ready.work;
    let pool = watcher(&work.app).await;
    let gate = closed_gate(&pool, AT_COMMIT).await;
    let id = sweep_of(&work.app, &work.owner, work.strategy).await;
    until(&pool, AT_THE_GATE).await;
    sqlx::query("update jobs set cancel_requested = true where target->>'sweep_id' = $1")
        .bind(id.to_string())
        .execute(&pool)
        .await
        .unwrap();
    until(&pool, BEHIND_A_ROW).await;
    gate.commit().await.unwrap();
    tokio::time::timeout(Wait::from_secs(30), async {
        while status_of(&ready, id).await != "cancelled" {
            tokio::time::sleep(Wait::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    let rows: Vec<(Uuid, String)> =
        sqlx::query_as("select id, status from runs where sweep_id = $1")
            .bind(id)
            .fetch_all(&pool)
            .await
            .unwrap();
    let done = rows.iter().filter(|(_, status)| status == "done").count();
    assert_eq!(done, 1, "{rows:?}");
    let agree = tokio::time::timeout(Wait::from_secs(10), async {
        while rows.iter().any(|(trial, status)| {
            let folder = run_folder(work.app.data_path(), work.owner_id, *trial);
            folder.exists() != (status == "done")
        }) {
            tokio::time::sleep(Wait::from_millis(20)).await;
        }
    });
    assert!(agree.await.is_ok(), "a row and its folder disagree");
    ready.work.app.stop().await;
}

#[tokio::test]
async fn an_adjustment_whose_client_leaves_during_its_commit_keeps_its_folder() {
    let ready = ready().await;
    let work = &ready.work;
    let pool = watcher(&work.app).await;
    let gate = closed_gate(&pool, AT_COMMIT).await;
    let path = format!("{RUNS}/{}/adjustments", ready.run);
    let body = json!({ "settings": { "slippage_pct": "1" } });
    tokio::select! {
        reply = work.app.call(Method::POST, &path, &work.owner, Some(body)) => {
            panic!("answered before its commit: {}", reply.text)
        }
        () = until(&pool, AT_THE_GATE) => {}
    }
    tokio::time::sleep(Wait::from_millis(500)).await;
    gate.commit().await.unwrap();
    until(&pool, "select exists (select 1 from run_adjustments)").await;
    let adjustment: Uuid = sqlx::query_scalar("select id from run_adjustments")
        .fetch_one(&pool)
        .await
        .unwrap();
    let run = run_folder(work.app.data_path(), work.owner_id, ready.run);
    let view = run.join("analysis").join(adjustment.to_string());
    tokio::time::sleep(Wait::from_millis(200)).await;
    assert!(view.exists(), "{} is gone", view.display());
    ready.work.app.stop().await;
}

#[tokio::test]
async fn an_adjustment_whose_commit_is_refused_leaves_no_folder() {
    let ready = settled_ready().await;
    let work = &ready.work;
    refused_at_commit(&work.app.pool, "insert on trial_ledger").await;
    let path = format!("{RUNS}/{}/adjustments", ready.run);
    let body = json!({ "settings": { "slippage_pct": "1" } });
    let reply = work
        .app
        .call(Method::POST, &path, &work.owner, Some(body))
        .await;
    assert_eq!(reply.status, 500, "{}", reply.text);
    let run = run_folder(work.app.data_path(), work.owner_id, ready.run);
    let views: Vec<String> = std::fs::read_dir(run.join("analysis"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect::<std::collections::BTreeSet<_>>()
        .into_iter()
        .collect();
    assert_eq!(views, ["base", "base-attribution"]);
    ready.work.app.stop().await;
}
