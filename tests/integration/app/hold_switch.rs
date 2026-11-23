use super::*;

const BEFORE_THE_OPEN: OffsetDateTime = datetime!(2026-10-30 09:14 +05:30);

#[tokio::test]
async fn with_no_hold_setting_a_run_starts_and_finishes_inside_the_session() {
    let harness = harness(FRIDAY_10, done).await;
    let job = harness.enqueue().await;
    let finished = harness.wait_for(job, "done").await;
    assert_eq!(finished.last_reason, None);
    assert_eq!(harness.counts(job).await, (0, 0));
    assert_eq!(harness.started.load(Ordering::SeqCst), 1);
    harness.stop().await;
}

#[tokio::test]
async fn with_the_hold_switched_off_a_run_starts_and_finishes_inside_the_session() {
    let harness = harness(FRIDAY_10, done).await;
    switch_hold(&harness.pool, false).await;
    let job = harness.enqueue().await;
    harness.wait_for(job, "done").await;
    assert_eq!(harness.started.load(Ordering::SeqCst), 1);
    harness.stop().await;
}

#[tokio::test]
async fn with_the_hold_off_a_run_running_at_the_open_is_not_stopped() {
    let harness = harness(BEFORE_THE_OPEN, forever).await;
    let job = harness.enqueue().await;
    harness.wait_for(job, "running").await;
    harness.clock.advance(Duration::minutes(1));
    harness.stays(job, "running").await;
    let running = harness.job(job).await;
    assert_eq!(running.last_reason, None);
    assert_eq!(harness.counts(job).await, (0, 0));
    assert_eq!(harness.started.load(Ordering::SeqCst), 1);
    harness.stop().await;
}

#[tokio::test]
async fn with_the_hold_off_a_weekday_with_no_fo_row_in_force_holds_nothing() {
    let harness = harness(datetime!(2026-10-30 20:00 +05:30), done).await;
    sqlx::query("delete from market_sessions where exchange = 'BSE' and segment = 'fo'")
        .execute(&harness.pool)
        .await
        .unwrap();
    let job = harness.enqueue().await;
    harness.wait_for(job, "done").await;
    harness.stop().await;
}

#[tokio::test]
async fn turning_the_hold_off_releases_the_queued_work_without_a_restart() {
    let harness = harness(FRIDAY_10, done).await;
    switch_hold(&harness.pool, true).await;
    let job = harness.enqueue().await;
    harness.stays(job, "queued").await;
    assert_eq!(harness.started.load(Ordering::SeqCst), 0);
    switch_hold(&harness.pool, false).await;
    harness.wait_for(job, "done").await;
    assert_eq!(harness.started.load(Ordering::SeqCst), 1);
    harness.stop().await;
}

#[tokio::test]
async fn turning_the_hold_on_inside_the_session_stops_a_running_job_and_queues_it_again() {
    let harness = harness(FRIDAY_10, forever).await;
    let job = harness.enqueue().await;
    harness.wait_for(job, "running").await;
    switch_hold(&harness.pool, true).await;
    let requeued = harness.wait_for(job, "queued").await;
    assert_eq!(requeued.last_reason.as_deref(), Some("requeued_at_open"));
    assert_eq!(harness.counts(job).await, (0, 1));
    harness.stays(job, "queued").await;
    assert_eq!(harness.started.load(Ordering::SeqCst), 1);
    harness.stop().await;
}
