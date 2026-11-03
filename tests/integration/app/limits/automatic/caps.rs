use super::*;

#[tokio::test]
async fn concurrent_automatic_followups_cannot_both_take_the_last_queue_slot() {
    let work = queued().await;
    let first = stored(&work.app.pool, work.owner_id, work.strategy).await;
    let second = stored(&work.app.pool, work.owner_id, work.strategy).await;
    seed_jobs(&work, work.owner_id, 49, "queued").await;
    let (left, right) = tokio::join!(
        follow(&work.app.pool, first, work.app.clock.now()),
        follow(&work.app.pool, second, work.app.clock.now()),
    );
    assert_eq!(
        usize::from(left.is_some()) + usize::from(right.is_some()),
        1
    );
    assert_eq!(
        queue::queued_count(&work.app.pool, Some(work.owner_id))
            .await
            .unwrap(),
        50
    );
    assert_eq!(intents(&work.app.pool, first).await.len(), 1);
    assert_eq!(intents(&work.app.pool, second).await.len(), 1);
    work.app.stop().await;
}

#[tokio::test]
async fn automatic_admission_does_not_share_another_users_full_creation_or_queue_budget() {
    let work = queued().await;
    let ann = stored(&work.app.pool, work.owner_id, work.strategy).await;
    let admin_id = crate::isolation::caller_of(&work.app, "admin").await.id;
    let strategy =
        crate::runs::strategy_of(&work.app, &work.admin, "admin follow-up", "NIFTY").await;
    let admin = stored(&work.app.pool, admin_id, strategy).await;
    seed_jobs(&work, work.owner_id, 30, "done").await;
    seed_jobs(&work, work.owner_id, 50, "queued").await;
    assert!(
        follow(&work.app.pool, ann, work.app.clock.now())
            .await
            .is_none()
    );
    assert!(
        follow(&work.app.pool, admin, work.app.clock.now())
            .await
            .is_some()
    );
    assert_eq!(intents(&work.app.pool, ann).await.len(), 1);
    work.app.stop().await;
}

#[tokio::test]
async fn automatic_followups_admit_the_thirtieth_creation_and_defer_at_the_exact_minute() {
    let work = queued().await;
    let first = stored(&work.app.pool, work.owner_id, work.strategy).await;
    let second = stored(&work.app.pool, work.owner_id, work.strategy).await;
    seed_jobs(&work, work.owner_id, 29, "done").await;
    let now = work.app.clock.now();
    assert!(follow(&work.app.pool, first, now).await.is_some());
    assert!(follow(&work.app.pool, second, now).await.is_none());
    assert_eq!(recent(&work).await, 30);
    let intent = intents(&work.app.pool, second).await;
    assert_eq!(intent.len(), 1);
    assert_eq!(intent[0].1, "queued");
    work.app
        .clock
        .advance(Duration::nanoseconds(59_999_999_999));
    assert!(
        follow(&work.app.pool, second, work.app.clock.now())
            .await
            .is_none()
    );
    work.app.clock.advance(Duration::nanoseconds(1));
    let admitted = follow(&work.app.pool, second, work.app.clock.now())
        .await
        .unwrap();
    assert_eq!(admitted.0, intent[0].0);
    assert_eq!(jobs(&work.app.pool, second).await, vec![admitted]);
    work.app.stop().await;
}

#[tokio::test]
async fn automatic_followups_accept_the_fiftieth_queued_job_and_defer_the_fifty_first() {
    let work = queued().await;
    let first = stored(&work.app.pool, work.owner_id, work.strategy).await;
    let second = stored(&work.app.pool, work.owner_id, work.strategy).await;
    seed_jobs(&work, work.owner_id, 49, "queued").await;
    assert!(
        follow(&work.app.pool, first, work.app.clock.now())
            .await
            .is_some()
    );
    assert!(
        follow(&work.app.pool, second, work.app.clock.now())
            .await
            .is_none()
    );
    assert_eq!(
        queue::queued_count(&work.app.pool, Some(work.owner_id))
            .await
            .unwrap(),
        50
    );
    assert_eq!(intents(&work.app.pool, second).await.len(), 1);
    setting(&work, "max_queued_jobs_per_user", json!(51)).await;
    let admitted = wait_for_job(&work.app.pool, second).await;
    assert_eq!(intents(&work.app.pool, second).await[0].0, admitted.0);
    assert_eq!(
        queue::queued_count(&work.app.pool, Some(work.owner_id))
            .await
            .unwrap(),
        51
    );
    work.app.stop().await;
}

#[tokio::test]
async fn concurrent_automatic_and_two_session_creations_share_the_last_creation_slot() {
    let work = queued().await;
    let first = stored(&work.app.pool, work.owner_id, work.strategy).await;
    let second = stored(&work.app.pool, work.owner_id, work.strategy).await;
    let other = work
        .app
        .login("ann", "ann's own password", "ann@example.com")
        .await;
    seed_jobs(&work, work.owner_id, 29, "done").await;
    let body = crate::runs::run_body(work.strategy, "2026-09-01", "2026-10-29");
    let left = request(&work, &work.owner, "/api/v1/runs", body.clone());
    let right = request(&work, &other, "/api/v1/runs", body);
    let (_, _, left, right) = tokio::join!(
        follow(&work.app.pool, first, work.app.clock.now()),
        follow(&work.app.pool, second, work.app.clock.now()),
        send(left),
        send(right),
    );
    for response in [left, right] {
        if response.status != 202 {
            error(&response, 429, "rate_limited");
        }
    }
    assert_eq!(recent(&work).await, 30);
    assert_eq!(intents(&work.app.pool, first).await.len(), 1);
    assert_eq!(intents(&work.app.pool, second).await.len(), 1);
    work.app.clock.advance(Duration::minutes(1));
    wait_for_job(&work.app.pool, first).await;
    wait_for_job(&work.app.pool, second).await;
    work.app.stop().await;
}

#[tokio::test]
async fn concurrent_duplicate_followups_register_one_analysis_and_one_job() {
    let work = queued().await;
    let run = stored(&work.app.pool, work.owner_id, work.strategy).await;
    let now = work.app.clock.now();
    let (left, right) = tokio::join!(
        follow(&work.app.pool, run, now),
        follow(&work.app.pool, run, now)
    );
    assert_eq!(left, right);
    let first = left.unwrap();
    assert_eq!(intents(&work.app.pool, run).await.len(), 1);
    assert_eq!(jobs(&work.app.pool, run).await, vec![first]);
    seed_jobs(&work, work.owner_id, 29, "done").await;
    assert_eq!(follow(&work.app.pool, run, now).await, Some(first));
    assert_eq!(recent(&work).await, 30);
    work.app.stop().await;
}
