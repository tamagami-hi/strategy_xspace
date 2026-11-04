use super::support::*;
use crate::app::Auth;
use crate::runs::run_body;
use reqwest::Method;
use serde_json::json;
use time::Duration;

mod adjustments;
mod caps;
mod quotas;
mod storage;

#[tokio::test]
async fn thirty_creations_are_counted_per_user_across_sessions_until_the_exact_minute_boundary() {
    let work = queued().await;
    let second = work
        .app
        .login("ann", "ann's own password", "ann@example.com")
        .await;
    for index in 0..30 {
        let auth = if index < 20 { &work.owner } else { &second };
        let response = create(&work, auth).await;
        assert_eq!(response.status, 202, "{}", response.text);
    }
    let before = counts(&work).await;
    let denied = create(&work, &second).await;
    error(&denied, 429, "rate_limited");
    assert_eq!(denied.headers["retry-after"], "60");
    assert_eq!(counts(&work).await, before);
    work.app
        .clock
        .advance(Duration::nanoseconds(59_999_999_999));
    let denied = create(&work, &work.owner).await;
    error(&denied, 429, "rate_limited");
    assert_eq!(denied.headers["retry-after"], "1");
    work.app.clock.advance(Duration::nanoseconds(1));
    assert_eq!(create(&work, &second).await.status, 202);
    assert_eq!(counts(&work).await, (31, 31, 0, 0));
    work.app.stop().await;
}

#[tokio::test]
async fn concurrent_creations_in_two_sessions_admit_exactly_thirty() {
    let work = queued().await;
    let second = work
        .app
        .login("ann", "ann's own password", "ann@example.com")
        .await;
    let mut tasks = tokio::task::JoinSet::new();
    for index in 0..32 {
        let auth = if index % 2 == 0 { &work.owner } else { &second };
        let request = request(
            &work,
            auth,
            "/api/v1/runs",
            run_body(work.strategy, "2026-09-01", "2026-10-29"),
        );
        tasks.spawn(send(request));
    }
    let mut accepted = 0;
    let mut rejected = 0;
    while let Some(response) = tasks.join_next().await {
        let response = response.unwrap();
        if response.status == 202 {
            accepted += 1;
        } else {
            error(&response, 429, "rate_limited");
            rejected += 1;
        }
    }
    assert_eq!((accepted, rejected), (30, 2));
    assert_eq!(counts(&work).await, (30, 30, 0, 0));
    work.app.stop().await;
}

#[tokio::test]
async fn full_creation_budgets_preserve_ownership_csrf_access_and_validation_refusals() {
    let work = queued().await;
    seed_jobs(&work, work.owner_id, 30, "done").await;
    error(&create(&work, &work.owner).await, 429, "rate_limited");
    error(&create(&work, &work.admin).await, 404, "not_found");
    let admin_strategy =
        crate::runs::strategy_of(&work.app, &work.admin, "admin straddle", "NIFTY").await;
    let separate = crate::runs::post_run(
        &work.app,
        &work.admin,
        run_body(admin_strategy, "2026-09-01", "2026-10-29"),
    )
    .await;
    assert_eq!(separate.status, 202, "{}", separate.text);
    error(
        &create(&work, &work.owner.without_csrf()).await,
        403,
        "csrf",
    );
    let missing = Auth {
        email: None,
        ..work.owner.clone()
    };
    error(&create(&work, &missing).await, 401, "access_required");
    let malformed = work
        .app
        .call(Method::POST, "/api/v1/runs", &work.owner, Some(json!({})))
        .await;
    error(&malformed, 400, "bad_request");
    assert_eq!(counts(&work).await, (0, 30, 0, 0));
    work.app.clock.advance(Duration::minutes(1));
    assert_eq!(create(&work, &work.owner).await.status, 202);
    work.app.stop().await;
}

#[tokio::test]
async fn a_failed_job_insert_rolls_back_the_run_and_does_not_spend_creation_budget() {
    let work = queued().await;
    seed_jobs(&work, work.owner_id, 29, "done").await;
    refuse_jobs(&work).await;
    error(&create(&work, &work.owner).await, 500, "internal");
    assert_eq!(counts(&work).await, (0, 29, 0, 0));
    allow_jobs(&work).await;
    assert_eq!(create(&work, &work.owner).await.status, 202);
    error(&create(&work, &work.owner).await, 429, "rate_limited");
    assert_eq!(counts(&work).await, (1, 30, 0, 0));
    work.app.stop().await;
}

#[tokio::test]
async fn automatic_followup_jobs_also_count_in_the_users_creation_window() {
    let ready = ready().await;
    let work = &ready.work;
    let completed = super::automatic::stored(&work.app.pool, work.owner_id, work.strategy).await;
    seed_jobs(work, work.owner_id, 29, "done").await;
    let mut transaction = work.app.pool.begin().await.unwrap();
    ssp_app::jobs::analysis::queue_full(
        &mut transaction,
        completed,
        None,
        "stored/base",
        ssp_app::clock::Clock::now(&*work.app.clock),
    )
    .await
    .unwrap()
    .unwrap();
    transaction.commit().await.unwrap();
    error(
        &send(adjustment(&ready, &work.owner, 1)).await,
        429,
        "rate_limited",
    );
    assert_eq!(counts(work).await, (2, 32, 0, 1));
    ready.work.app.stop().await;
}
