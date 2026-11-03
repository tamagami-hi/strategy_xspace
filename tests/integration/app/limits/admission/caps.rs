use super::*;

#[tokio::test]
async fn the_seeded_queue_cap_accepts_the_fiftieth_job_but_not_the_fifty_first() {
    let work = queued().await;
    seed_jobs(&work, work.owner_id, 49, "queued").await;
    assert_eq!(create(&work, &work.owner).await.status, 202);
    let before = counts(&work).await;
    let denied = create(&work, &work.owner).await;
    error(&denied, 409, "limit_reached");
    assert!(
        denied.body["error"]["message"]
            .as_str()
            .unwrap()
            .contains("50")
    );
    assert!(denied.headers.get("retry-after").is_none());
    assert_eq!(counts(&work).await, before);
    work.app.stop().await;
}

#[tokio::test]
async fn a_changed_cap_counts_every_queued_owned_kind_but_not_busy_or_other_users_jobs() {
    let work = queued().await;
    setting(&work, "max_queued_jobs_per_user", json!(2)).await;
    seed_jobs(&work, work.owner_id, 2, "queued").await;
    error(&create(&work, &work.owner).await, 409, "limit_reached");
    sqlx::query(
        "update jobs set status = 'claimed' where id = \
        (select id from jobs where owner_id = $1 limit 1)",
    )
    .bind(work.owner_id)
    .execute(&work.app.pool)
    .await
    .unwrap();
    let admin_id = crate::isolation::caller_of(&work.app, "admin").await.id;
    seed_jobs(&work, admin_id, 50, "queued").await;
    assert_eq!(create(&work, &work.owner).await.status, 202);
    error(&create(&work, &work.owner).await, 409, "limit_reached");
    work.app.stop().await;
}

#[tokio::test]
async fn concurrent_creations_cannot_both_take_the_last_queue_slot() {
    let work = queued().await;
    seed_jobs(&work, work.owner_id, 49, "queued").await;
    let (left, right) = tokio::join!(create(&work, &work.owner), create(&work, &work.owner));
    let mut statuses = [left.status, right.status];
    statuses.sort_unstable();
    assert_eq!(statuses, [202, 409]);
    for response in [&left, &right] {
        if response.status == 409 {
            error(response, 409, "limit_reached");
        }
    }
    assert_eq!(counts(&work).await, (1, 50, 0, 0));
    work.app.stop().await;
}

#[tokio::test]
async fn an_absent_queue_setting_is_unconfigured_instead_of_inventing_a_fallback() {
    let work = queued().await;
    sqlx::query("delete from settings where key = 'max_queued_jobs_per_user'")
        .execute(&work.app.pool)
        .await
        .unwrap();
    error(&create(&work, &work.owner).await, 422, "unconfigured");
    assert_eq!(counts(&work).await, (0, 0, 0, 0));
    work.app.stop().await;
}
