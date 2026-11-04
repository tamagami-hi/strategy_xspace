use super::*;
use serde_json::Value;
use ssp_app::jobs::builder::run_folder;
use std::fs;
use uuid::Uuid;

async fn sweep(work: &Work, status: &str, bytes: Option<i64>) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into sweeps (id, owner_id, strategy_id, strategy_version, kind, search, \
         parameters, objective, run_fields, trials_total, trials_done, status, results_bytes) \
         values ($1, $2, $3, 1, 'grid', 'grid', '{}', 'net_pnl', '{}', 1, 1, $4, $5)",
    )
    .bind(id)
    .bind(work.owner_id)
    .bind(work.strategy)
    .bind(status)
    .bind(bytes)
    .execute(&work.app.pool)
    .await
    .unwrap();
    id
}

async fn analysis(work: &Work, status: &str, bytes: Option<i64>) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into analyses (id, owner_id, subject_kind, subject_ids, kind, automatic, \
         parameters, seed, status, output_path, results_bytes) values ($1, $2, 'run', \
         array[$1]::uuid[], 'full', true, '{}', 1, $3, 'unused', $4)",
    )
    .bind(id)
    .bind(work.owner_id)
    .bind(status)
    .bind(bytes)
    .execute(&work.app.pool)
    .await
    .unwrap();
    id
}

async fn counter(work: &Work, table: &str, id: Uuid, bytes: i64) {
    let statement = match table {
        "sweeps" => "update sweeps set results_bytes = $2 where id = $1",
        _ => "update analyses set results_bytes = $2 where id = $1",
    };
    sqlx::query(statement)
        .bind(id)
        .bind(bytes)
        .execute(&work.app.pool)
        .await
        .unwrap();
}

async fn usage_row(work: &Work) -> Value {
    let reply = work
        .app
        .call(Method::GET, "/api/v1/admin/usage", &work.admin, None)
        .await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["user"]["username"] == "ann")
        .unwrap()
        .clone()
}

#[tokio::test]
async fn recorded_analysis_and_sweep_bytes_count_beside_runs_up_to_the_exact_quota() {
    let work = queued().await;
    assert_eq!(create(&work, &work.owner).await.status, 202);
    usage(&work, 1_000).await;
    sweep(&work, "done", Some(200)).await;
    analysis(&work, "done", Some(30)).await;
    analysis(&work, "failed", Some(4)).await;
    quota(&work, Some(1_234)).await;
    assert_eq!(create(&work, &work.owner).await.status, 202);
    quota(&work, Some(1_233)).await;
    let denied = create(&work, &work.owner).await;
    error(&denied, 409, "limit_reached");
    let message = denied.body["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("1234") && message.contains("1233"),
        "{message}"
    );
    work.app.stop().await;
}

#[tokio::test]
async fn an_ended_analysis_or_sweep_without_a_counter_is_unknown_until_it_has_one() {
    let work = queued().await;
    quota(&work, Some(1_000_000)).await;
    for status in ["done", "failed", "cancelled"] {
        let row = analysis(&work, status, None).await;
        error(&create(&work, &work.owner).await, 422, "unconfigured");
        counter(&work, "analyses", row, 1).await;
        assert_eq!(create(&work, &work.owner).await.status, 202, "{status}");
        let row = sweep(&work, status, None).await;
        error(&create(&work, &work.owner).await, 422, "unconfigured");
        counter(&work, "sweeps", row, 1).await;
        assert_eq!(create(&work, &work.owner).await.status, 202, "{status}");
    }
    work.app.stop().await;
}

#[tokio::test]
async fn work_still_going_has_no_counter_to_miss() {
    let work = queued().await;
    quota(&work, Some(1_000_000)).await;
    for status in ["queued", "running"] {
        analysis(&work, status, None).await;
        sweep(&work, status, None).await;
    }
    assert_eq!(create(&work, &work.owner).await.status, 202);
    work.app.stop().await;
}

#[tokio::test]
async fn admin_usage_adds_every_counter_and_says_when_one_is_missing() {
    let work = queued().await;
    assert_eq!(create(&work, &work.owner).await.status, 202);
    usage(&work, 1_000).await;
    sweep(&work, "done", Some(200)).await;
    analysis(&work, "done", Some(34)).await;
    let row = usage_row(&work).await;
    assert_eq!(row["storage_bytes"], 1_234);
    assert_eq!(row["storage_known"], true);
    analysis(&work, "failed", None).await;
    let row = usage_row(&work).await;
    assert_eq!(row["storage_bytes"], 1_234);
    assert_eq!(row["storage_known"], false);
    work.app.stop().await;
}

#[tokio::test]
async fn an_analysis_cancelled_in_the_queue_records_what_an_earlier_attempt_left() {
    let ready = ready().await;
    let work = &ready.work;
    let base = run_folder(work.app.data_path(), work.owner_id, ready.run).join("analysis/base");
    fs::write(base.join("report.json"), "left by").unwrap();
    fs::create_dir(base.join("tables")).unwrap();
    fs::write(base.join("tables/stray.parquet"), "an attempt").unwrap();
    let job: Uuid = sqlx::query_scalar("select id from jobs where kind = 'analysis'")
        .fetch_one(&work.app.pool)
        .await
        .unwrap();
    let cancelled = work
        .app
        .call(
            Method::POST,
            &format!("/api/v1/admin/jobs/{job}/cancel"),
            &work.admin,
            None,
        )
        .await;
    assert_eq!(cancelled.status, 202, "{}", cancelled.text);
    let recorded: (String, Option<i64>) =
        sqlx::query_as("select status, results_bytes from analyses where owner_id = $1")
            .bind(work.owner_id)
            .fetch_one(&work.app.pool)
            .await
            .unwrap();
    assert_eq!(recorded, ("cancelled".to_string(), Some(17)));
    ready.work.app.stop().await;
}

#[tokio::test]
async fn a_quota_set_on_the_account_refuses_the_next_job_and_clearing_it_admits_again() {
    let work = queued().await;
    assert_eq!(create(&work, &work.owner).await.status, 202);
    usage(&work, 10).await;
    let account = format!("/api/v1/admin/users/{}", work.owner_id);
    let body = json!({"storage_quota_bytes": 9});
    let set = work
        .app
        .call(Method::PATCH, &account, &work.admin, Some(body))
        .await;
    assert_eq!(set.status, 200, "{}", set.text);
    error(&create(&work, &work.owner).await, 409, "limit_reached");
    let body = json!({"storage_quota_bytes": null});
    let cleared = work
        .app
        .call(Method::PATCH, &account, &work.admin, Some(body))
        .await;
    assert_eq!(cleared.status, 200, "{}", cleared.text);
    assert_eq!(create(&work, &work.owner).await.status, 202);
    work.app.stop().await;
}
