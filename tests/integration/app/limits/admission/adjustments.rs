use super::*;
use crate::app::Reply;
use crate::commit_races::{AT_THE_GATE, BEHIND_A_ROW, closed_gate, until, watcher};
use ssp_app::clock::Clock;
use ssp_app::db::run_delete;
use ssp_app::jobs::market_read::{self, ReadEnd};
use uuid::Uuid;

async fn adjusted_as_a_market_read_ends(ready: &Ready) -> Reply {
    let work = &ready.work;
    let pool = watcher(&work.app).await;
    let read: Uuid = sqlx::query_scalar(
        "select id from analyses where kind = 'attribution' and subject_ids = array[$1]",
    )
    .bind(ready.run)
    .fetch_one(&pool)
    .await
    .unwrap();
    let gate = closed_gate(&pool, "not deferrable").await;
    let (reply, ()) = tokio::join!(send(adjustment(ready, &work.owner, 1)), async {
        until(&pool, AT_THE_GATE).await;
        let now = work.app.clock.now();
        let mut ending = pool.begin().await.unwrap();
        market_read::mirror(&mut ending, None, read, ReadEnd::Done, now)
            .await
            .unwrap();
        ending.commit().await.unwrap();
        gate.commit().await.unwrap();
    });
    reply
}

async fn assert_adjusted_with_its_analysis(ready: &Ready, reply: &Reply) {
    let work = &ready.work;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let jobs: Vec<(String, String)> = sqlx::query_as(
        "select kind, status from jobs where owner_id = $1 and target->>'analysis_id' = $2",
    )
    .bind(work.owner_id)
    .bind(reply.body["analysis_id"].as_str().unwrap())
    .fetch_all(&work.app.pool)
    .await
    .unwrap();
    assert_eq!(jobs, [("analysis".to_string(), "queued".to_string())]);
    assert_eq!(views(ready).len(), 3);
}

#[tokio::test]
async fn a_market_read_ending_during_an_adjustment_may_take_the_last_creation_of_the_minute() {
    let ready = quiet().await;
    let work = &ready.work;
    seed_jobs(work, work.owner_id, 29, "done").await;
    let reply = adjusted_as_a_market_read_ends(&ready).await;
    assert_adjusted_with_its_analysis(&ready, &reply).await;
    error(
        &send(adjustment(&ready, &work.owner, 2)).await,
        429,
        "rate_limited",
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_market_read_ending_during_an_adjustment_may_take_the_last_queue_slot() {
    let ready = quiet().await;
    let work = &ready.work;
    setting(work, "max_queued_jobs_per_user", json!(2)).await;
    let reply = adjusted_as_a_market_read_ends(&ready).await;
    assert_adjusted_with_its_analysis(&ready, &reply).await;
    error(
        &send(adjustment(&ready, &work.owner, 2)).await,
        409,
        "limit_reached",
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn an_adjustment_of_a_run_deleted_meanwhile_is_not_found_and_leaves_nothing() {
    let ready = quiet().await;
    let work = &ready.work;
    let pool = watcher(&work.app).await;
    let mut deleting = pool.begin().await.unwrap();
    run_delete::remove(&mut deleting, ready.run, work.app.clock.now())
        .await
        .unwrap();
    let (reply, ()) = tokio::join!(send(adjustment(&ready, &work.owner, 1)), async {
        until(&pool, BEHIND_A_ROW).await;
        deleting.commit().await.unwrap();
    });
    error(&reply, 404, "not_found");
    let (runs, _, adjustments, trials) = counts(work).await;
    assert_eq!((runs, adjustments, trials), (0, 0, 1));
    assert_eq!(views(&ready).len(), 2);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn repeated_adjustments_reuse_their_trial_job_and_bytes_at_full_rate_queue_and_quota() {
    let ready = quiet().await;
    let work = &ready.work;
    for index in 1..=30 {
        let reply = send(adjustment(&ready, &work.owner, index)).await;
        assert_eq!(reply.status, 201, "{}", reply.text);
        work.app.clock.advance(Duration::milliseconds(100));
    }
    error(
        &send(adjustment(&ready, &work.owner, 31)).await,
        429,
        "rate_limited",
    );
    setting(work, "max_queued_jobs_per_user", json!(1)).await;
    quota(work, Some(0)).await;
    let before = counts(work).await;
    let stored_bytes = bytes(work).await;
    let second = work
        .app
        .login("ann", "ann's own password", "ann@example.com")
        .await;
    for index in [1, 30, 1] {
        let reply = send(adjustment(&ready, &second, index)).await;
        assert_eq!(reply.status, 200, "{}", reply.text);
        assert_eq!(reply.body["trial_recorded"], false);
        assert_eq!(reply.body["metrics"]["family_trials"], 31);
    }
    assert_eq!(counts(work).await, before);
    assert_eq!(bytes(work).await, stored_bytes);
    assert_eq!(views(&ready).len(), 32);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn concurrent_duplicate_adjustments_reuse_the_last_creation_slot_without_an_extra_trial() {
    let ready = quiet().await;
    let work = &ready.work;
    seed_jobs(work, work.owner_id, 29, "done").await;
    let left = adjustment(&ready, &work.owner, 1);
    let right = adjustment(&ready, &work.owner, 1);
    let (left, right) = tokio::join!(send(left), send(right));
    let mut statuses = [left.status, right.status];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 201], "{} {}", left.text, right.text);
    assert_eq!(left.body["adjustment_id"], right.body["adjustment_id"]);
    assert_eq!(counts(work).await, (1, 34, 1, 2));
    error(
        &send(adjustment(&ready, &work.owner, 2)).await,
        429,
        "rate_limited",
    );
    assert_eq!(views(&ready).len(), 3);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn concurrent_adjustments_check_updated_storage_before_accepting_more_work() {
    let ready = quiet().await;
    let work = &ready.work;
    let initial = bytes(work).await;
    assert!(initial > 0);
    quota(work, Some(initial)).await;
    let (left, right) = tokio::join!(
        send(adjustment(&ready, &work.owner, 1)),
        send(adjustment(&ready, &work.owner, 2))
    );
    let mut statuses = [left.status, right.status];
    statuses.sort_unstable();
    assert_eq!(statuses, [201, 409], "{} {}", left.text, right.text);
    for reply in [&left, &right] {
        if reply.status == 409 {
            error(reply, 409, "limit_reached");
        }
    }
    let written: u64 = views(&ready)
        .into_iter()
        .filter(|path| !path.ends_with("base") && !path.ends_with("base-attribution"))
        .map(|path| {
            std::fs::read_dir(path.join("view"))
                .unwrap()
                .map(|entry| entry.unwrap().metadata().unwrap().len())
                .sum::<u64>()
        })
        .sum();
    assert!(written > 0);
    assert_eq!(bytes(work).await, initial + i64::try_from(written).unwrap());
    assert_eq!(counts(work).await, (1, 5, 1, 2));
    ready.work.app.stop().await;
}

#[tokio::test]
async fn concurrent_adjustments_cannot_both_take_the_last_queue_slot() {
    let ready = quiet().await;
    let work = &ready.work;
    setting(work, "max_queued_jobs_per_user", json!(2)).await;
    let (left, right) = tokio::join!(
        send(adjustment(&ready, &work.owner, 1)),
        send(adjustment(&ready, &work.owner, 2))
    );
    let mut statuses = [left.status, right.status];
    statuses.sort_unstable();
    assert_eq!(statuses, [201, 409], "{} {}", left.text, right.text);
    assert_eq!(counts(work).await, (1, 5, 1, 2));
    assert_eq!(views(&ready).len(), 3);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn an_adjustment_job_failure_rolls_back_the_trial_bytes_and_new_view_directory() {
    let ready = quiet().await;
    let work = &ready.work;
    let initial = bytes(work).await;
    let before = counts(work).await;
    refuse_jobs(work).await;
    error(
        &send(adjustment(&ready, &work.owner, 1)).await,
        500,
        "internal",
    );
    assert_eq!(counts(work).await, before);
    assert_eq!(bytes(work).await, initial);
    assert_eq!(views(&ready).len(), 2);
    allow_jobs(work).await;
    assert_eq!(send(adjustment(&ready, &work.owner, 1)).await.status, 201);
    assert!(bytes(work).await > initial);
    ready.work.app.stop().await;
}
