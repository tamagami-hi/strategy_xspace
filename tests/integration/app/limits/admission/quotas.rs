use super::*;

#[tokio::test]
async fn personal_quota_overrides_default_and_compares_bytes_above_two_to_the_fifty_third_exactly()
{
    let work = queued().await;
    assert_eq!(create(&work, &work.owner).await.status, 202);
    let limit = 9_007_199_254_740_993_i64;
    quota(&work, Some(limit)).await;
    setting(&work, "default_user_quota_bytes", json!(0)).await;
    usage(&work, limit + 1).await;
    let before = counts(&work).await;
    let denied = create(&work, &work.owner).await;
    error(&denied, 409, "limit_reached");
    let message = denied.body["error"]["message"].as_str().unwrap();
    assert!(message.contains(&(limit + 1).to_string()) && message.contains(&limit.to_string()));
    assert_eq!(counts(&work).await, before);
    let admin_strategy =
        crate::runs::strategy_of(&work.app, &work.admin, "admin straddle", "NIFTY").await;
    let separate = crate::runs::post_run(
        &work.app,
        &work.admin,
        run_body(admin_strategy, "2026-09-01", "2026-10-29"),
    )
    .await;
    assert_eq!(separate.status, 202, "{}", separate.text);
    let admin_id = crate::isolation::caller_of(&work.app, "admin").await.id;
    sqlx::query("update runs set results_bytes = $2 where owner_id = $1")
        .bind(admin_id)
        .bind(i64::MAX)
        .execute(&work.app.pool)
        .await
        .unwrap();
    usage(&work, limit).await;
    assert_eq!(create(&work, &work.owner).await.status, 202);
    usage(&work, 0).await;
    quota(&work, Some(0)).await;
    assert_eq!(create(&work, &work.owner).await.status, 202);
    work.app.stop().await;
}

#[tokio::test]
async fn default_null_missing_and_unknown_storage_are_explicit_without_a_fabricated_quota() {
    let work = queued().await;
    assert_eq!(create(&work, &work.owner).await.status, 202);
    usage(&work, 2).await;
    setting(&work, "default_user_quota_bytes", json!(1)).await;
    error(&create(&work, &work.owner).await, 409, "limit_reached");
    setting(&work, "default_user_quota_bytes", serde_json::Value::Null).await;
    assert_eq!(create(&work, &work.owner).await.status, 202);
    sqlx::query("update runs set results_bytes = null, status = 'done' where owner_id = $1")
        .bind(work.owner_id)
        .execute(&work.app.pool)
        .await
        .unwrap();
    setting(&work, "default_user_quota_bytes", json!(5)).await;
    error(&create(&work, &work.owner).await, 422, "unconfigured");
    sqlx::query("delete from settings where key = 'default_user_quota_bytes'")
        .execute(&work.app.pool)
        .await
        .unwrap();
    assert_eq!(create(&work, &work.owner).await.status, 202);
    work.app.stop().await;
}

#[tokio::test]
async fn malformed_quota_configuration_is_not_rounded_or_treated_as_unlimited() {
    let work = queued().await;
    for value in [json!(1.0), json!("1"), json!(-1), json!(u64::MAX)] {
        sqlx::query("update settings set value = $1 where key = 'default_user_quota_bytes'")
            .bind(value)
            .execute(&work.app.pool)
            .await
            .unwrap();
        error(&create(&work, &work.owner).await, 422, "unconfigured");
    }
    assert_eq!(counts(&work).await, (0, 0, 0, 0));
    work.app.stop().await;
}

#[tokio::test]
async fn finished_analysis_bytes_without_a_recorded_counter_remain_unknown_under_a_quota() {
    let ready = ready().await;
    let work = &ready.work;
    let initial = bytes(work).await;
    quota(work, Some(initial + 1_000_000)).await;
    sqlx::query("update analyses set status = 'done' where owner_id = $1")
        .bind(work.owner_id)
        .execute(&work.app.pool)
        .await
        .unwrap();
    error(
        &send(adjustment(&ready, &work.owner, 1)).await,
        422,
        "unconfigured",
    );
    assert_eq!(views(&ready).len(), 1);
    quota(work, None).await;
    assert_eq!(send(adjustment(&ready, &work.owner, 1)).await.status, 201);
    ready.work.app.stop().await;
}
