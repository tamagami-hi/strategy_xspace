use crate::app::Auth;
use crate::limits::support::{Work, queued, ready};
use crate::runs::{post_run, run_body};
use reqwest::Method;
use serde_json::{Value, json};

const PLANS: &str = "/api/v1/brokerage-plans";
const ADMIN_PLANS: &str = "/api/v1/admin/brokerage-plans";

fn plan() -> Value {
    json!({
        "name": "Flat", "instrument_kind": "index_option", "per_order_paise": 2000,
        "effective_from": "2026-01-01",
    })
}

async fn entered(work: &Work) -> i64 {
    let app = &work.app;
    let reply = app
        .call(Method::POST, ADMIN_PLANS, &work.admin, Some(plan()))
        .await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body["id"].as_i64().unwrap()
}

#[tokio::test]
async fn every_signed_in_user_reads_the_plans_the_admin_entered() {
    let work = queued().await;
    let id = entered(&work).await;
    let reply = work.app.call(Method::GET, PLANS, &work.owner, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let items = reply.body["items"].as_array().unwrap();
    let found = items.iter().find(|item| item["id"] == id).unwrap();
    assert_eq!(found["name"], "Flat");
    assert_eq!(found["per_order_paise"], 2000);
    assert_eq!(found["verified"], false);
    work.app.stop().await;
}

#[tokio::test]
async fn no_one_reads_the_plans_without_signing_in_and_a_user_changes_none() {
    let work = queued().await;
    let id = entered(&work).await;
    let stranger = Auth::default();
    let refused = work.app.call(Method::GET, PLANS, &stranger, None).await;
    assert_eq!(refused.status, 401, "{}", refused.text);
    let app = &work.app;
    let write = app
        .call(Method::POST, PLANS, &work.owner, Some(plan()))
        .await;
    assert_eq!(write.status, 405, "{}", write.text);
    let admin = app
        .call(Method::POST, ADMIN_PLANS, &work.owner, Some(plan()))
        .await;
    assert_eq!(admin.status, 403, "{}", admin.text);
    let path = format!("{ADMIN_PLANS}/{id}/verify");
    let verify = app
        .call(Method::POST, &path, &work.owner, Some(json!({})))
        .await;
    assert_eq!(verify.status, 403, "{}", verify.text);
    work.app.stop().await;
}

#[tokio::test]
async fn a_user_who_is_not_the_admin_runs_with_a_plan_the_admin_entered() {
    let ready = ready().await;
    let work = ready.work;
    let id = entered(&work).await;
    let mut body = run_body(work.strategy, "2026-10-26", "2026-10-28");
    body["brokerage_plan_id"] = json!(id);
    let reply = post_run(&work.app, &work.owner, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let run = reply.body["run_id"]
        .as_str()
        .unwrap()
        .parse::<uuid::Uuid>()
        .unwrap();
    let run: Option<i64> = sqlx::query_scalar("select brokerage_plan_id from runs where id = $1")
        .bind(run)
        .fetch_one(&work.app.pool)
        .await
        .unwrap();
    assert_eq!(run, Some(id));
    work.app.stop().await;
}
