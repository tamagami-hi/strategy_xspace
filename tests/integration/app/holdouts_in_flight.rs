use crate::app::Reply;
use crate::runs::{post_run, run_body};
use crate::strategy::{create, edited};
use crate::sweeps::{Held, SWEEPS, grid_body, held, post};
use reqwest::Method;
use serde_json::json;
use uuid::Uuid;

async fn lock(held: &Held, strategy: Uuid, from: &str, to: &str) -> Reply {
    let path = format!("/api/v1/strategies/{strategy}/holdout");
    let body = json!({"from_date": from, "to_date": to});
    held.app
        .call(Method::POST, &path, &held.ann, Some(body))
        .await
}

#[tokio::test]
async fn a_queued_run_over_the_dates_refuses_the_lock_and_one_beside_them_does_not() {
    let held = held().await;
    let body = run_body(held.strategy, "2026-10-26", "2026-10-26");
    let queued = post_run(&held.app, &held.ann, body).await;
    assert_eq!(queued.status, 202, "{}", queued.text);
    let refused = lock(&held, held.strategy, "2026-10-26", "2026-10-28").await;
    assert_eq!(refused.status, 409, "{}", refused.text);
    assert_eq!(
        refused.body["error"]["code"], "conflict",
        "{}",
        refused.text
    );
    let beside = lock(&held, held.strategy, "2026-10-27", "2026-10-28").await;
    assert_eq!(beside.status, 201, "{}", beside.text);
    held.app.stop().await;
}

#[tokio::test]
async fn a_queued_sweep_refuses_the_lock_until_it_is_cancelled() {
    let held = held().await;
    let reply = post(&held.app, &held.ann, grid_body(held.strategy)).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let id = reply.body["sweep_id"].as_str().unwrap();
    let refused = lock(&held, held.strategy, "2026-10-28", "2026-10-28").await;
    assert_eq!(refused.status, 409, "{}", refused.text);
    let path = format!("{SWEEPS}/{id}/cancel");
    let cancelled = held
        .app
        .call(Method::POST, &path, &held.ann, Some(json!({})))
        .await;
    assert_eq!(cancelled.status, 202, "{}", cancelled.text);
    let locked = lock(&held, held.strategy, "2026-10-28", "2026-10-28").await;
    assert_eq!(locked.status, 201, "{}", locked.text);
    held.app.stop().await;
}

#[tokio::test]
async fn a_run_and_a_lock_at_the_same_moment_never_both_pass() {
    let held = held().await;
    for round in 0..6 {
        let name = format!("raced {round}");
        let made = create(&held.app, &held.ann, &name, edited(|_| {})).await;
        assert_eq!(made.status, 201, "{}", made.text);
        let strategy: Uuid = made.body["id"].as_str().unwrap().parse().unwrap();
        let body = run_body(strategy, "2026-10-26", "2026-10-28");
        let (run, locked) = tokio::join!(
            post_run(&held.app, &held.ann, body),
            lock(&held, strategy, "2026-10-26", "2026-10-28")
        );
        let both = run.status == 202 && locked.status == 201;
        assert!(!both, "round {round}: {} {}", run.text, locked.text);
        assert!(run.status == 202 || locked.status == 201, "round {round}");
    }
    held.app.stop().await;
}
