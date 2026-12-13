use super::*;

async fn idle() -> (TestApp, Uuid, Uuid) {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    app.user(&admin, "ann").await;
    let owner = crate::isolation::caller_of(&app, "ann").await.id;
    let strategy = Uuid::now_v7();
    sqlx::query(
        "insert into strategies (id, owner_id, name, latest_version, archived) \
         values ($1, $2, 'deferred fixture', 1, false)",
    )
    .bind(strategy)
    .bind(owner)
    .execute(&app.pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into strategy_versions (strategy_id, version, owner_id, created_by, spec, \
         schema_version) values ($1, 1, $2, $2, '{}', 1)",
    )
    .bind(strategy)
    .bind(owner)
    .execute(&app.pool)
    .await
    .unwrap();
    (app, owner, strategy)
}

#[tokio::test]
async fn deferred_followups_survive_runner_restart_and_concurrent_retries_exactly_once() {
    let (app, owner, strategy) = idle().await;
    let run = stored(&app.pool, owner, strategy).await;
    sqlx::query("update settings set value = '1' where key = 'max_queued_jobs_per_user'")
        .execute(&app.pool)
        .await
        .unwrap();
    let mut connection = app.pool.acquire().await.unwrap();
    let blocking = queue::enqueue(
        &mut connection,
        Some(owner),
        Kind::Analysis,
        &json!({}),
        START - Duration::minutes(2),
    )
    .await
    .unwrap();
    drop(connection);
    assert!(follow(&app.pool, run, START).await.is_none());
    let intent = intents(&app.pool, run).await;
    assert_eq!(intent.len(), 1);
    let before = ticking(&app).await;
    tokio::time::sleep(Wait::from_millis(100)).await;
    assert!(jobs(&app.pool, run).await.is_empty());
    stop(before).await;
    sqlx::query("update jobs set status = 'cancelled' where id = $1")
        .bind(blocking.id)
        .execute(&app.pool)
        .await
        .unwrap();
    let left = ticking(&app).await;
    let right = ticking(&app).await;
    let admitted = wait_for_job(&app.pool, run).await;
    assert_eq!(admitted.0, intent[0].0);
    stop(left).await;
    stop(right).await;
    let again = ticking(&app).await;
    tokio::time::sleep(Wait::from_millis(100)).await;
    assert_eq!(jobs(&app.pool, run).await, vec![admitted]);
    assert_eq!(intents(&app.pool, run).await, intent);
    let row = queue::by_id(&app.pool, admitted.1).await.unwrap().unwrap();
    assert_eq!(row.status, "queued");
    assert_eq!(row.created_at, START);
    stop(again).await;
    app.stop().await;
}

#[tokio::test]
async fn automatic_followups_wait_for_missing_configuration_without_inventing_a_queue_cap() {
    let (app, owner, strategy) = idle().await;
    let run = stored(&app.pool, owner, strategy).await;
    sqlx::query("delete from settings where key = 'max_queued_jobs_per_user'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert!(follow(&app.pool, run, START).await.is_none());
    assert_eq!(intents(&app.pool, run).await.len(), 1);
    ssp_app::db::settings::seed_admin_settings(&app.pool, 1, 5_000)
        .await
        .unwrap();
    let runner = ticking(&app).await;
    wait_for_job(&app.pool, run).await;
    stop(runner).await;
    app.stop().await;
}

#[tokio::test]
async fn automatic_followups_keep_unknown_byte_usage_conservative_until_quota_is_unset() {
    let (app, owner, strategy) = idle().await;
    let run = stored(&app.pool, owner, strategy).await;
    sqlx::query("update users set storage_quota_bytes = 100 where id = $1")
        .bind(owner)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("update runs set results_bytes = null where id = $1")
        .bind(run)
        .execute(&app.pool)
        .await
        .unwrap();
    assert!(follow(&app.pool, run, START).await.is_none());
    let intent = intents(&app.pool, run).await;
    assert_eq!(intent.len(), 1);
    sqlx::query("update users set storage_quota_bytes = null where id = $1")
        .bind(owner)
        .execute(&app.pool)
        .await
        .unwrap();
    let runner = ticking(&app).await;
    assert_eq!(wait_for_job(&app.pool, run).await.0, intent[0].0);
    stop(runner).await;
    app.stop().await;
}

#[tokio::test]
async fn an_automatic_job_insert_failure_keeps_one_intent_for_retry() {
    let (app, owner, strategy) = idle().await;
    let run = stored(&app.pool, owner, strategy).await;
    sqlx::raw_sql(
        "create function refuse_followup() returns trigger language plpgsql as $$ begin \
         raise exception 'test follow-up retry'; end $$; create trigger refuse_followup \
         before insert on jobs for each row execute function refuse_followup()",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    let mut connection = app.pool.acquire().await.unwrap();
    let result = analysis::queue_full(&mut connection, run, None, "stored/base", START).await;
    assert!(
        result.is_ok(),
        "the completed result must not fail: {result:?}"
    );
    assert!(result.unwrap().is_none());
    drop(connection);
    let intent = intents(&app.pool, run).await;
    assert_eq!(intent.len(), 1);
    assert!(jobs(&app.pool, run).await.is_empty());
    sqlx::query("drop trigger refuse_followup on jobs")
        .execute(&app.pool)
        .await
        .unwrap();
    let runner = ticking(&app).await;
    assert_eq!(wait_for_job(&app.pool, run).await.0, intent[0].0);
    stop(runner).await;
    app.stop().await;
}

#[tokio::test]
async fn a_deferred_margin_is_queued_as_a_market_read_once_there_is_room() {
    let (app, owner, strategy) = idle().await;
    let run = stored(&app.pool, owner, strategy).await;
    sqlx::query("update settings set value = '1' where key = 'max_queued_jobs_per_user'")
        .execute(&app.pool)
        .await
        .unwrap();
    let mut connection = app.pool.acquire().await.unwrap();
    let blocking = queue::enqueue(
        &mut connection,
        Some(owner),
        Kind::Analysis,
        &json!({}),
        START - Duration::minutes(2),
    )
    .await
    .unwrap();
    let deferred =
        analysis::queue_read(&mut connection, MARGIN, run, None, "stored/base", START).await;
    drop(connection);
    assert_eq!(deferred.unwrap(), None);
    let read_kind = "select j.kind from analyses a join jobs j \
        on j.target->>'analysis_id' = a.id::text where a.kind = 'margin' \
        and a.subject_ids = array[$1]";
    let kinds = || sqlx::query_scalar::<_, String>(read_kind).bind(run);
    assert!(kinds().fetch_all(&app.pool).await.unwrap().is_empty());
    sqlx::query("update jobs set status = 'cancelled' where id = $1")
        .bind(blocking.id)
        .execute(&app.pool)
        .await
        .unwrap();
    analysis::resume_full(&app.pool, START).await.unwrap();
    assert_eq!(kinds().fetch_all(&app.pool).await.unwrap(), ["market_read"]);
    let output: String =
        sqlx::query_scalar("select output_path from analyses where kind = 'margin'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(output, "stored/base-margin");
    app.stop().await;
}

#[tokio::test]
async fn a_deferred_attribution_is_queued_as_a_market_read_once_there_is_room() {
    let (app, owner, strategy) = idle().await;
    let run = stored(&app.pool, owner, strategy).await;
    sqlx::query("update settings set value = '1' where key = 'max_queued_jobs_per_user'")
        .execute(&app.pool)
        .await
        .unwrap();
    let mut connection = app.pool.acquire().await.unwrap();
    let blocking = queue::enqueue(
        &mut connection,
        Some(owner),
        Kind::Analysis,
        &json!({}),
        START - Duration::minutes(2),
    )
    .await
    .unwrap();
    let deferred = analysis::queue_read(
        &mut connection,
        ATTRIBUTION,
        run,
        None,
        "stored/base",
        START,
    )
    .await;
    drop(connection);
    assert_eq!(deferred.unwrap(), None);
    let read_kind = "select j.kind from analyses a join jobs j \
        on j.target->>'analysis_id' = a.id::text where a.kind = 'attribution' \
        and a.subject_ids = array[$1]";
    let kinds = || sqlx::query_scalar::<_, String>(read_kind).bind(run);
    assert!(kinds().fetch_all(&app.pool).await.unwrap().is_empty());
    sqlx::query("update jobs set status = 'cancelled' where id = $1")
        .bind(blocking.id)
        .execute(&app.pool)
        .await
        .unwrap();
    analysis::resume_full(&app.pool, START).await.unwrap();
    assert_eq!(kinds().fetch_all(&app.pool).await.unwrap(), ["market_read"]);
    let output: String =
        sqlx::query_scalar("select output_path from analyses where kind = 'attribution'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(output, "stored/base-attribution");
    app.stop().await;
}
