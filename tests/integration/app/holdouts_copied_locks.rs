use crate::app::{Auth, Reply};
use crate::builder::ended;
use crate::copies::support::{copied_id, copy};
use crate::holdouts::{FROM, TO, spend_body};
use crate::limits::support::{Ready, Work, ready};
use crate::runs::{RUNS, post_run, run_body};
use crate::runs_ohlc::{adverse, ohlc_body};
use crate::strategy::STRATEGIES;
use crate::strategy_hidden::replay_body;
use crate::sweeps::{SWEEPS, grid_body};
use crate::walk_forward;
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

const BY_ITS_ORIGINAL: &str = "the hold-out from 2026-10-27 to 2026-10-28 of your strategy \
     \"straddle\", of the same family of copies, is locked";

pub async fn call(work: &Work, auth: &Auth, path: &str, body: Value) -> Reply {
    work.app.clock.advance(time::Duration::seconds(3));
    work.app.call(Method::POST, path, auth, Some(body)).await
}

pub async fn given(work: &Work, giver: &Auth, source: Uuid, receiver: &str) -> Uuid {
    let reply = copy(&work.app, giver, source, receiver, None).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    copied_id(&reply)
}

pub async fn lock(work: &Work, owner: &Auth, strategy: Uuid, from: &str, to: &str) -> Reply {
    let path = format!("{STRATEGIES}/{strategy}/holdout");
    let body = json!({"from_date": from, "to_date": to});
    call(work, owner, &path, body).await
}

pub async fn locked(work: &Work, owner: &Auth, strategy: Uuid) -> String {
    let reply = lock(work, owner, strategy, FROM, TO).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body["holdout_id"].as_str().unwrap().to_string()
}

pub async fn spend(work: &Work, owner: &Auth, holdout: &str) -> Reply {
    let path = format!("/api/v1/holdouts/{holdout}/spend");
    call(work, owner, &path, spend_body()).await
}

pub fn every_run(strategy: Uuid) -> [(String, Value); 5] {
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

pub fn refused(reply: &Reply, message: &str, at: &str) {
    assert_eq!(reply.status, 409, "{at}: {}", reply.text);
    let error = &reply.body["error"];
    assert_eq!(error["code"], "holdout_locked", "{at}: {}", reply.text);
    assert_eq!(error["message"], message, "{at}");
    let dates = json!([{"from_date": FROM, "to_date": TO}]);
    assert_eq!(error["details"], dates, "{at}");
}

pub async fn done(ready: Ready) {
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
    let run = free.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(&work.app, run).await.0, "done");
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
