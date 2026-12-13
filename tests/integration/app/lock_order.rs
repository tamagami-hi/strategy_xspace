use crate::analyses::{ask, base_of};
use crate::analysis_delete::ANALYSES;
use crate::attribution_follow::{settled, settled_ready};
use crate::commit_races::{AT_THE_GATE, BEHIND_A_ROW, closed_gate, sweep_of, until, watcher};
use crate::limits::support::{Ready, Work, queued};
use crate::market_read::asked;
use crate::runs::{RUNS, post_run, run_body};
use crate::strategy_delete::removed;
use crate::sweep_job::{status_of, swept};
use crate::sweeps::{SWEEPS, held};
use crate::walk_forward_held::plain_run;
use reqwest::Method;
use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};
use ssp_app::clock::Clock;
use ssp_app::jobs::queue::{self, JobRow, Kind};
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
async fn an_analysis_s_delete_and_its_runner_take_their_rows_in_one_order() {
    let ready = settled_ready().await;
    let work = &ready.work;
    let id = base_of(work, ready.run).await;
    let pool = watcher(&work.app).await;
    let mut runner = pool.begin().await.unwrap();
    let job =
        "update jobs set last_reason = last_reason where target->>'analysis_id' = $1::uuid::text";
    changed(&mut runner, job, id).await.unwrap();
    let path = format!("{ANALYSES}/{id}");
    let (reply, marked) = tokio::join!(
        work.app.call(Method::DELETE, &path, &work.owner, None),
        async {
            until(&pool, BEHIND_A_ROW).await;
            let analysis = "update analyses set status = status where id = $1";
            let marked = changed(&mut runner, analysis, id).await;
            runner.commit().await.unwrap();
            marked
        }
    );
    assert!(marked.is_ok(), "{marked:?}");
    assert_eq!(reply.status, 204, "{}", reply.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_trial_s_record_and_its_sweep_s_end_take_their_rows_in_one_order() {
    let ready = settled_ready().await;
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

struct Compared {
    ready: Ready,
    pool: PgPool,
    other: Uuid,
    others: Uuid,
    analysis: Uuid,
    job: Uuid,
}

const THE_JOB: &str = "update jobs set last_reason = last_reason where id = $1";
const THE_ANALYSIS: &str = "update analyses set status = status where id = $1";

async fn compared() -> Compared {
    let ready = settled_ready().await;
    let work = &ready.work;
    let other = plain_run(&ready, work.strategy, "2026-10-23", "2026-10-26").await;
    settled(&work.app.pool, other).await;
    let body = json!({
        "subject_kind": "compare", "subject_ids": [ready.run, other], "kind": "full",
    });
    let (analysis, job) = asked(&ask(&ready, body).await);
    let pool = watcher(&work.app).await;
    let its_own = base_of(work, other).await;
    let others: Uuid = sqlx::query_scalar(
        "select id from jobs where status = 'queued' and target->>'analysis_id' = $1",
    )
    .bind(its_own.to_string())
    .fetch_one(&pool)
    .await
    .unwrap();
    assert!(others < job);
    Compared {
        ready,
        pool,
        other,
        others,
        analysis,
        job,
    }
}

#[tokio::test]
async fn a_strategy_s_removal_and_a_run_s_delete_take_a_comparison_s_jobs_in_one_order() {
    let compared = compared().await;
    let (work, pool) = (&compared.ready.work, &compared.pool);
    let mut deleting = pool.begin().await.unwrap();
    changed(&mut deleting, THE_JOB, compared.others)
        .await
        .unwrap();
    let (reply, marked) = tokio::join!(removed(work, work.strategy, "?results=true"), async {
        until(pool, BEHIND_A_ROW).await;
        let mut marked = changed(&mut deleting, THE_JOB, compared.job).await;
        if marked.is_ok() {
            let run = "update runs set status = status where id = $1";
            marked = changed(&mut deleting, run, compared.other).await;
        }
        deleting.rollback().await.unwrap();
        marked
    });
    assert!(marked.is_ok(), "{marked:?}");
    assert_eq!(reply.status, 204, "{}", reply.text);
    compared.ready.work.app.stop().await;
}

#[tokio::test]
async fn a_strategy_s_removal_and_a_comparison_s_cancel_or_delete_take_their_rows_in_one_order() {
    let compared = compared().await;
    let (work, pool) = (&compared.ready.work, &compared.pool);
    let mut cancelling = pool.begin().await.unwrap();
    changed(&mut cancelling, THE_JOB, compared.job)
        .await
        .unwrap();
    let (reply, marked) = tokio::join!(removed(work, work.strategy, "?results=true"), async {
        until(pool, BEHIND_A_ROW).await;
        let marked = changed(&mut cancelling, THE_ANALYSIS, compared.analysis).await;
        cancelling.commit().await.unwrap();
        marked
    });
    assert!(marked.is_ok(), "{marked:?}");
    assert_eq!(reply.status, 204, "{}", reply.text);
    compared.ready.work.app.stop().await;
}

#[tokio::test]
async fn a_strategy_stays_while_a_comparison_of_its_runs_is_claimed_or_finishing() {
    let compared = compared().await;
    let (work, pool) = (&compared.ready.work, &compared.pool);
    let mut claiming = pool.begin().await.unwrap();
    let claim = "update jobs set status = 'claimed' where id = $1";
    changed(&mut claiming, claim, compared.job).await.unwrap();
    let (reply, ()) = tokio::join!(removed(work, work.strategy, "?results=true"), async {
        until(pool, BEHIND_A_ROW).await;
        claiming.commit().await.unwrap();
    });
    assert_eq!(reply.status, 409, "{}", reply.text);
    let mut finishing = pool.begin().await.unwrap();
    changed(&mut finishing, THE_JOB, compared.job)
        .await
        .unwrap();
    let reply = removed(work, work.strategy, "?results=true").await;
    assert_eq!(reply.status, 409, "{}", reply.text);
    let marked = changed(&mut finishing, THE_ANALYSIS, compared.analysis).await;
    assert!(marked.is_ok(), "{marked:?}");
    finishing.commit().await.unwrap();
    compared.ready.work.app.stop().await;
}

async fn claimed_while_it_goes(
    work: &Work,
    path: &str,
    row: &'static str,
    id: Uuid,
) -> (Option<JobRow>, u16) {
    let pool = watcher(&work.app).await;
    let mut holding = pool.begin().await.unwrap();
    changed(&mut holding, row, id).await.unwrap();
    let (reply, claimed) = tokio::join!(
        work.app.call(Method::DELETE, path, &work.owner, None),
        async {
            until(&pool, BEHIND_A_ROW).await;
            let now = work.app.clock.now();
            let claimed = queue::claim(&pool, &[Kind::Analysis], "a worker", now).await;
            holding.rollback().await.unwrap();
            claimed.unwrap()
        }
    );
    (claimed, reply.status)
}

#[tokio::test]
async fn a_queued_analysis_is_not_claimed_while_its_run_or_sweep_goes() {
    let ready = settled_ready().await;
    let work = &ready.work;
    let run = "update runs set status = status where id = $1";
    let path = format!("{RUNS}/{}", ready.run);
    let claimed = claimed_while_it_goes(work, &path, run, ready.run).await;
    assert_eq!(claimed, (None, 204));
    let id = swept(&ready).await;
    let sweep = "update sweeps set status = status where id = $1";
    let path = format!("{SWEEPS}/{id}");
    let claimed = claimed_while_it_goes(work, &path, sweep, id).await;
    assert_eq!(claimed, (None, 204));
    ready.work.app.stop().await;
}
