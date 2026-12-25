use crate::app::{Auth, Reply};
use crate::copies::support::{copied_id, copy};
use crate::holdouts::{FROM, TO, spend_body};
use crate::holdouts_copied_dates as family;
use crate::holdouts_spent_dates::lock_as;
use crate::limits::support::{Ready, Work, ready};
use crate::runs::{RUNS, post_run, run_body};
use crate::runs_ohlc::{adverse, ohlc_body};
use crate::strategy::STRATEGIES;
use crate::strategy_hidden::replay_body;
use crate::sweeps::{SWEEPS, grid_body, held};
use crate::walk_forward;
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

const BY_ITS_ORIGINAL: &str = "the hold-out from 2026-10-27 to 2026-10-28 of your strategy \
     \"straddle\", which this one was copied from, is locked";

async fn call(work: &Work, auth: &Auth, path: &str, body: Value) -> Reply {
    work.app.clock.advance(time::Duration::seconds(3));
    work.app.call(Method::POST, path, auth, Some(body)).await
}

async fn given(work: &Work, giver: &Auth, source: Uuid, receiver: &str) -> Uuid {
    let reply = copy(&work.app, giver, source, receiver, None).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    copied_id(&reply)
}

async fn lock(work: &Work, owner: &Auth, strategy: Uuid, from: &str, to: &str) -> Reply {
    let path = format!("{STRATEGIES}/{strategy}/holdout");
    let body = json!({"from_date": from, "to_date": to});
    call(work, owner, &path, body).await
}

async fn locked(work: &Work, owner: &Auth, strategy: Uuid) -> String {
    let reply = lock(work, owner, strategy, FROM, TO).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body["holdout_id"].as_str().unwrap().to_string()
}

async fn spend(work: &Work, owner: &Auth, holdout: &str) -> Reply {
    let path = format!("/api/v1/holdouts/{holdout}/spend");
    call(work, owner, &path, spend_body()).await
}

fn every_run(strategy: Uuid) -> [(String, Value); 5] {
    let run = run_body(strategy, "2026-10-26", FROM);
    let mut minutes = ohlc_body(strategy, adverse());
    minutes["date_from"] = json!("2026-10-26");
    minutes["date_to"] = json!(FROM);
    let mut replay = replay_body(strategy);
    replay["date"] = json!(TO);
    [
        (RUNS.to_string(), run.clone()),
        (format!("{RUNS}/pair"), json!({"runs": [run, minutes]})),
        (SWEEPS.to_string(), grid_body(strategy)),
        (
            format!("{SWEEPS}/walk-forward"),
            walk_forward::body(strategy),
        ),
        ("/api/v1/replays".to_string(), replay),
    ]
}

fn refused(reply: &Reply, message: &str, at: &str) {
    assert_eq!(reply.status, 409, "{at}: {}", reply.text);
    let error = &reply.body["error"];
    assert_eq!(error["code"], "holdout_locked", "{at}: {}", reply.text);
    assert_eq!(error["message"], message, "{at}");
    let dates = json!([{"from_date": FROM, "to_date": TO}]);
    assert_eq!(error["details"], dates, "{at}");
}

async fn done(ready: Ready) {
    ready.work.app.stop().await;
}

#[tokio::test]
async fn every_way_to_run_a_copy_over_its_original_s_locked_dates_is_refused() {
    let ready = ready().await;
    let work = &ready.work;
    let copied = given(work, &work.owner, work.strategy, "ann").await;
    let below = given(work, &work.owner, copied, "ann").await;
    locked(work, &work.owner, work.strategy).await;
    for strategy in [copied, below] {
        for (path, body) in every_run(strategy) {
            let reply = call(work, &work.owner, &path, body).await;
            refused(&reply, BY_ITS_ORIGINAL, &path);
        }
    }
    let own = "the strategy's hold-out from 2026-10-27 to 2026-10-28 is locked";
    for (path, body) in every_run(work.strategy) {
        let reply = call(work, &work.owner, &path, body).await;
        refused(&reply, own, &path);
    }
    let beside = run_body(copied, "2026-10-26", "2026-10-26");
    let clear = post_run(&work.app, &work.owner, beside).await;
    assert_eq!(clear.status, 202, "{}", clear.text);
    done(ready).await;
}

#[tokio::test]
async fn a_copy_s_hold_out_waits_for_its_original_s_over_the_same_dates_and_is_then_spent() {
    let ready = ready().await;
    let work = &ready.work;
    let copied = given(work, &work.owner, work.strategy, "ann").await;
    let theirs = locked(work, &work.owner, copied).await;
    let original = locked(work, &work.owner, work.strategy).await;
    let early = spend(work, &work.owner, &theirs).await;
    refused(&early, BY_ITS_ORIGINAL, "the copy's spend");
    for holdout in [original, theirs] {
        let reply = spend(work, &work.owner, &holdout).await;
        assert_eq!(reply.status, 202, "{}", reply.text);
    }
    done(ready).await;
}

#[tokio::test]
async fn another_user_s_lock_neither_stops_a_copy_nor_is_told() {
    let ready = ready().await;
    let work = &ready.work;
    let bob = work.app.user(&work.admin, "bob").await;
    let theirs = given(work, &work.owner, work.strategy, "bob").await;
    let back = given(work, &bob, theirs, "ann").await;
    locked(work, &bob, theirs).await;
    let over = || run_body(back, "2026-10-26", FROM);
    let free = call(work, &work.owner, RUNS, over()).await;
    assert_eq!(free.status, 202, "{}", free.text);
    sqlx::query("update runs set status = 'done', finished_at = now()")
        .execute(&work.app.pool)
        .await
        .unwrap();
    locked(work, &work.owner, work.strategy).await;
    let own = call(work, &work.owner, RUNS, over()).await;
    refused(&own, BY_ITS_ORIGINAL, "a copy given back");
    sqlx::query("delete from holdouts where strategy_id = $1")
        .bind(theirs)
        .execute(&work.app.pool)
        .await
        .unwrap();
    for (path, body) in every_run(theirs) {
        let reply = call(work, &bob, &path, body).await;
        let code = &reply.body["error"]["code"];
        assert_ne!(code, "holdout_locked", "{path}: {}", reply.text);
        assert!(!reply.text.contains("hold-out"), "{path}: {}", reply.text);
    }
    done(ready).await;
}

#[tokio::test]
async fn a_lock_waits_for_the_work_of_the_user_s_own_copies_and_never_for_another_s() {
    let ready = ready().await;
    let work = &ready.work;
    drop(work.app.user(&work.admin, "bob").await);
    let theirs = given(work, &work.owner, work.strategy, "bob").await;
    let copied = given(work, &work.owner, work.strategy, "ann").await;
    let below = given(work, &work.owner, copied, "ann").await;
    let running = "insert into runs (id, owner_id, strategy_id, strategy_version, name, \
         date_from, date_to, data_mode, fill_model, status) select $1, owner_id, id, 1, 'going', \
         '2026-10-26', '2026-10-27', 'per_second', 'next_touch', 'running' \
         from strategies where id = $2";
    for strategy in [theirs, below] {
        sqlx::query(running)
            .bind(Uuid::now_v7())
            .bind(strategy)
            .execute(&work.app.pool)
            .await
            .unwrap();
    }
    let reply = lock(work, &work.owner, work.strategy, FROM, TO).await;
    assert_eq!(reply.status, 409, "{}", reply.text);
    assert_eq!(
        reply.body["error"]["message"],
        "a run or sweep of your copy \"straddle (copy) (copy)\" over these dates has not ended"
    );
    sqlx::query("update runs set status = 'done' where strategy_id = $1")
        .bind(below)
        .execute(&work.app.pool)
        .await
        .unwrap();
    locked(work, &work.owner, work.strategy).await;
    done(ready).await;
}

#[tokio::test]
async fn a_removed_original_s_lock_nobody_can_spend_stops_its_copy_no_more() {
    let ready = ready().await;
    let work = &ready.work;
    let copied = given(work, &work.owner, work.strategy, "ann").await;
    locked(work, &work.owner, work.strategy).await;
    let over = || run_body(copied, "2026-10-26", FROM);
    let stopped = call(work, &work.owner, RUNS, over()).await;
    refused(&stopped, BY_ITS_ORIGINAL, "before the removal");
    sqlx::query("update strategies set removed_at = now(), archived = true where id = $1")
        .bind(work.strategy)
        .execute(&work.app.pool)
        .await
        .unwrap();
    let free = call(work, &work.owner, RUNS, over()).await;
    assert_eq!(free.status, 202, "{}", free.text);
    done(ready).await;
}

#[tokio::test]
async fn a_copy_s_run_and_its_original_s_lock_at_the_same_moment_never_both_pass() {
    let held = held().await;
    let (app, ann) = (&held.app, &held.ann);
    for round in 0..6 {
        let source = family::given(&held, ann, held.strategy, "ann").await;
        let copied = family::given(&held, ann, source, "ann").await;
        let (run, lock) = tokio::join!(
            post_run(app, ann, run_body(copied, "2026-10-26", FROM)),
            lock_as(&held, ann, source, (FROM, TO))
        );
        let both = run.status == 202 && lock.status == 201;
        assert!(!both, "round {round}: {} {}", run.text, lock.text);
        assert!(run.status == 202 || lock.status == 201, "round {round}");
    }
    held.app.stop().await;
}
