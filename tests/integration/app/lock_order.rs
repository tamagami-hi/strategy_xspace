use crate::commit_races::{AT_THE_GATE, BEHIND_A_ROW, closed_gate, sweep_of, until, watcher};
use crate::limits::support::{queued, ready};
use crate::runs::{RUNS, post_run, run_body};
use crate::sweep_job::status_of;
use crate::sweeps::{SWEEPS, held};
use reqwest::Method;
use serde_json::json;
use sqlx::{Postgres, Transaction};
use std::time::Duration as Wait;
use uuid::Uuid;

const AT_ONCE: &str = "not deferrable";

async fn changed(
    transaction: &mut Transaction<'static, Postgres>,
    statement: &'static str,
    id: Uuid,
) -> sqlx::Result<()> {
    sqlx::query(statement)
        .bind(id)
        .execute(&mut **transaction)
        .await?;
    Ok(())
}

#[tokio::test]
async fn a_sweep_s_cancel_and_the_runner_take_their_rows_in_one_order() {
    let held = held().await;
    let id = sweep_of(&held.app, &held.ann, held.strategy).await;
    let pool = watcher(&held.app).await;
    let mut runner = pool.begin().await.unwrap();
    let job =
        "update jobs set last_reason = last_reason where target->>'sweep_id' = $1::uuid::text";
    changed(&mut runner, job, id).await.unwrap();
    let cancel = format!("{SWEEPS}/{id}/cancel");
    let (reply, marked) = tokio::join!(
        held.app
            .call(Method::POST, &cancel, &held.ann, Some(json!({}))),
        async {
            until(&pool, BEHIND_A_ROW).await;
            let sweep = "update sweeps set status = status where id = $1";
            let marked = changed(&mut runner, sweep, id).await;
            runner.commit().await.unwrap();
            marked
        }
    );
    assert!(marked.is_ok(), "{marked:?}");
    assert_eq!(reply.status, 202, "{}", reply.text);
    held.app.stop().await;
}

#[tokio::test]
async fn a_run_s_cancel_and_the_runner_take_their_rows_in_one_order() {
    let work = queued().await;
    let body = run_body(work.strategy, "2026-09-01", "2026-10-29");
    let reply = post_run(&work.app, &work.owner, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let id: Uuid = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    let pool = watcher(&work.app).await;
    let mut runner = pool.begin().await.unwrap();
    let job = "update jobs set last_reason = last_reason where target->>'run_id' = $1::uuid::text";
    changed(&mut runner, job, id).await.unwrap();
    let cancel = format!("{RUNS}/{id}/cancel");
    let (reply, marked) = tokio::join!(
        work.app.call(Method::POST, &cancel, &work.owner, None),
        async {
            until(&pool, BEHIND_A_ROW).await;
            let run = "update runs set status = status where id = $1";
            let marked = changed(&mut runner, run, id).await;
            runner.commit().await.unwrap();
            marked
        }
    );
    assert!(marked.is_ok(), "{marked:?}");
    assert_eq!(reply.status, 202, "{}", reply.text);
    work.app.stop().await;
}

#[tokio::test]
async fn a_trial_s_record_and_its_sweep_s_end_take_their_rows_in_one_order() {
    let ready = ready().await;
    let work = &ready.work;
    let pool = watcher(&work.app).await;
    let gate = closed_gate(&pool, AT_ONCE).await;
    let id = sweep_of(&work.app, &work.owner, work.strategy).await;
    until(&pool, AT_THE_GATE).await;
    let (ended, ()) = tokio::join!(
        async {
            let mut ending = pool.begin().await?;
            let sweep = "update sweeps set status = status where id = $1";
            changed(&mut ending, sweep, id).await?;
            let trials = "update runs set error = error where sweep_id = $1 and status = 'queued'";
            changed(&mut ending, trials, id).await?;
            ending.commit().await
        },
        async {
            until(&pool, BEHIND_A_ROW).await;
            gate.commit().await.unwrap();
        }
    );
    assert!(ended.is_ok(), "{ended:?}");
    tokio::time::timeout(Wait::from_secs(60), async {
        while !["done", "failed"].contains(&status_of(&ready, id).await.as_str()) {
            tokio::time::sleep(Wait::from_millis(50)).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(status_of(&ready, id).await, "done");
    ready.work.app.stop().await;
}
