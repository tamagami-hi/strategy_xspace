use crate::limits::support::{Ready, ready};
use crate::runs::{post_run, run_body};
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

pub const FROM: &str = "2026-10-27";
pub const TO: &str = "2026-10-28";

pub fn strategy_path(ready: &Ready) -> String {
    format!("/api/v1/strategies/{}/holdout", ready.work.strategy)
}

pub fn spend_body() -> Value {
    json!({
        "strategy_version": 1, "name": "the last look", "data_mode": "per_second",
        "bar_timeframe": null, "fill_model": "next_touch", "capital_paise": 50_000_000,
        "brokerage_plan_id": null, "include_untrusted_days": false,
    })
}

pub async fn locked(ready: &Ready) -> String {
    let work = &ready.work;
    let body = json!({"from_date": FROM, "to_date": TO});
    let path = strategy_path(ready);
    let reply = work
        .app
        .call(Method::POST, &path, &work.owner, Some(body))
        .await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body["holdout_id"].as_str().unwrap().to_string()
}

pub async fn spend(ready: &Ready, id: &str, body: Value) -> crate::app::Reply {
    let path = format!("/api/v1/holdouts/{id}/spend");
    let work = &ready.work;
    work.app
        .call(Method::POST, &path, &work.owner, Some(body))
        .await
}

#[tokio::test]
async fn a_lock_refuses_every_run_and_sweep_that_touches_it_and_a_second_lock() {
    let ready = ready().await;
    let work = &ready.work;
    let id = locked(&ready).await;
    assert!(id.parse::<Uuid>().is_ok());
    let touching = run_body(work.strategy, "2026-10-26", FROM);
    let run = post_run(&work.app, &work.owner, touching).await;
    assert_eq!(run.status, 409, "{}", run.text);
    assert_eq!(run.body["error"]["code"], "holdout_locked");
    let sweep = crate::sweeps::post(
        &work.app,
        &work.owner,
        crate::sweeps::grid_body(work.strategy),
    )
    .await;
    assert_eq!(sweep.status, 409, "{}", sweep.text);
    let beside = run_body(work.strategy, "2026-10-26", "2026-10-26");
    let clear = post_run(&work.app, &work.owner, beside).await;
    assert_eq!(clear.status, 202, "{}", clear.text);
    let path = strategy_path(&ready);
    let body = json!({"from_date": "2026-10-29", "to_date": "2026-10-30"});
    let again = work
        .app
        .call(Method::POST, &path, &work.owner, Some(body))
        .await;
    assert_eq!(again.status, 409, "{}", again.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_bad_range_is_refused_and_only_the_owner_locks() {
    let ready = ready().await;
    let work = &ready.work;
    let path = strategy_path(&ready);
    for body in [
        json!({"from_date": TO, "to_date": FROM}),
        json!({"from_date": "soon", "to_date": TO}),
    ] {
        let reply = work
            .app
            .call(Method::POST, &path, &work.owner, Some(body))
            .await;
        assert_eq!(reply.status, 400, "{}", reply.text);
    }
    let bob = work.app.user(&work.admin, "bob").await;
    let body = json!({"from_date": FROM, "to_date": TO});
    let refused = work.app.call(Method::POST, &path, &bob, Some(body)).await;
    assert_eq!(refused.status, 404, "{}", refused.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_hold_out_reads_for_its_owner_and_the_admin_alone() {
    let ready = ready().await;
    let work = &ready.work;
    let path = strategy_path(&ready);
    let none = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(none.status, 404, "{}", none.text);
    let id = locked(&ready).await;
    let read = work.app.call(Method::GET, &path, &work.owner, None).await;
    assert_eq!(read.status, 200, "{}", read.text);
    assert_eq!(read.body["holdout_id"], id);
    assert_eq!(read.body["from_date"], FROM);
    assert_eq!(read.body["to_date"], TO);
    assert!(read.body["locked_ts"].is_i64());
    assert_eq!(read.body["spent_ts"], Value::Null);
    assert_eq!(read.body["spent_run_id"], Value::Null);
    let admin = work.app.call(Method::GET, &path, &work.admin, None).await;
    assert_eq!(admin.status, 200, "{}", admin.text);
    let bob = work.app.user(&work.admin, "bob").await;
    assert_eq!(
        work.app.call(Method::GET, &path, &bob, None).await.status,
        404
    );
    ready.work.app.stop().await;
}

#[tokio::test]
async fn spending_runs_once_over_the_locked_range_and_never_twice() {
    let ready = ready().await;
    let work = &ready.work;
    let id = locked(&ready).await;
    let reply = spend(&ready, &id, spend_body()).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run: Uuid = reply.body["run_id"].as_str().unwrap().parse().unwrap();
    assert!(reply.body["job_id"].is_string());
    let row: (bool, String, String) = sqlx::query_as(
        "select holdout_spent, date_from::text, date_to::text from runs where id = $1",
    )
    .bind(run)
    .fetch_one(&work.app.pool)
    .await
    .unwrap();
    assert_eq!(row, (true, FROM.to_string(), TO.to_string()));
    let read = work
        .app
        .call(Method::GET, &strategy_path(&ready), &work.owner, None)
        .await;
    assert_eq!(read.body["spent_run_id"], json!(run));
    assert!(read.body["spent_ts"].is_i64(), "{}", read.text);
    let again = spend(&ready, &id, spend_body()).await;
    assert_eq!(again.status, 409, "{}", again.text);
    let shown = work
        .app
        .call(
            Method::GET,
            &format!("/api/v1/runs/{run}"),
            &work.owner,
            None,
        )
        .await;
    assert_eq!(shown.body["holdout_spent"], true, "{}", shown.text);
    assert_eq!(shown.body["family_trials_before"], 1, "{}", shown.text);
    let after = run_body(work.strategy, FROM, TO);
    let open = post_run(&work.app, &work.owner, after).await;
    assert_eq!(open.status, 202, "{}", open.text);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn only_the_owner_spends_and_a_bad_field_spends_nothing() {
    let ready = ready().await;
    let work = &ready.work;
    let id = locked(&ready).await;
    let bob = work.app.user(&work.admin, "bob").await;
    let path = format!("/api/v1/holdouts/{id}/spend");
    let refused = work
        .app
        .call(Method::POST, &path, &bob, Some(spend_body()))
        .await;
    assert_eq!(refused.status, 404, "{}", refused.text);
    let mut bad = spend_body();
    bad["fill_model"] = json!("luck");
    assert_eq!(spend(&ready, &id, bad).await.status, 400);
    let mut dated = spend_body();
    dated["date_from"] = json!(FROM);
    assert_eq!(spend(&ready, &id, dated).await.status, 400);
    let mut gone = spend_body();
    gone["strategy_version"] = json!(9);
    assert_eq!(spend(&ready, &id, gone).await.status, 404);
    let read = work
        .app
        .call(Method::GET, &strategy_path(&ready), &work.owner, None)
        .await;
    assert_eq!(read.body["spent_ts"], Value::Null);
    ready.work.app.stop().await;
}

#[tokio::test]
async fn two_spends_at_the_same_moment_run_once_and_a_retry_is_refused() {
    let ready = ready().await;
    let work = &ready.work;
    let id = locked(&ready).await;
    let (one, other) = tokio::join!(
        spend(&ready, &id, spend_body()),
        spend(&ready, &id, spend_body())
    );
    let mut statuses = [one.status, other.status];
    statuses.sort_unstable();
    assert_eq!(statuses, [202, 409], "{} {}", one.text, other.text);
    let won = if one.status == 202 { &one } else { &other };
    let retried = spend(&ready, &id, spend_body()).await;
    assert_eq!(retried.status, 409, "{}", retried.text);
    let spent: (i64, Option<Uuid>) = sqlx::query_as(
        "select (select count(*) from runs where holdout_spent), \
         (select spent_run_id from holdouts where id = $1)",
    )
    .bind(id.parse::<Uuid>().unwrap())
    .fetch_one(&work.app.pool)
    .await
    .unwrap();
    assert_eq!(spent.0, 1);
    assert_eq!(json!(spent.1), won.body["run_id"]);
    ready.work.app.stop().await;
}
