use crate::app::{Auth, TestApp};
use crate::isolation::caller_of;
use crate::market_read::claimed_elsewhere;
use crate::runs::{RUNS, builder_jobs, post_run, run_body, started, strategy_of};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use uuid::Uuid;

async fn queued(app: &TestApp, auth: &Auth, strategy: Uuid) -> Uuid {
    let reply = post_run(app, auth, run_body(strategy, "2026-09-01", "2026-10-29")).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    reply.body["run_id"].as_str().unwrap().parse().unwrap()
}

async fn statuses(app: &TestApp, run: Uuid) -> (String, String, bool) {
    sqlx::query_as(
        "select r.status, j.status, j.cancel_requested from runs r join jobs j \
         on j.target->>'run_id' = r.id::text where r.id = $1",
    )
    .bind(run)
    .fetch_one(&app.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn the_owner_lists_and_reads_a_run_with_its_configuration_and_base_view() {
    let app = started().await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let strategy = strategy_of(&app, &ann, "straddle", "NIFTY").await;
    let run = queued(&app, &ann, strategy).await;
    let listed = app.call(Method::GET, RUNS, &ann, None).await;
    assert_eq!(listed.status, 200, "{}", listed.text);
    assert_eq!(listed.body["total"], 1);
    assert_eq!(
        listed.body["items"][0],
        json!({
            "id": run, "name": "straddle",
            "strategy": {"id": strategy, "name": "straddle", "version": 1},
            "date_from": "2026-09-01", "date_to": "2026-10-29", "status": "queued",
            "days_done": null, "days_total": null, "metrics": null,
        })
    );
    let read = app
        .call(Method::GET, &format!("{RUNS}/{run}"), &ann, None)
        .await;
    assert_eq!(read.status, 200, "{}", read.text);
    let body = &read.body;
    assert_eq!(body["strategy"]["version"], 1);
    assert_eq!(
        (
            &body["data_mode"],
            &body["fill_model"],
            &body["capital_paise"]
        ),
        (
            &json!("per_second"),
            &json!("next_touch"),
            &json!(50_000_000)
        )
    );
    assert_eq!(
        body["base_view"]["filters"]["dte"],
        json!([0, 1, 2, 3, 4, 5, 6])
    );
    assert_eq!(
        body["base_view"]["slippage"],
        json!({"pct_of_premium": 0.5})
    );
    assert_eq!(
        (&body["status"], &body["job"]["status"]),
        (&json!("queued"), &json!("queued"))
    );
    assert_eq!(
        (
            &body["shared_by"],
            &body["current_adjustment_id"],
            &body["analyses"]
        ),
        (&Value::Null, &Value::Null, &json!([]))
    );
    let filtered = format!("{RUNS}?strategy_id={}&status=done", strategy);
    let none = app.call(Method::GET, &filtered, &ann, None).await;
    assert_eq!(none.body["items"], json!([]));
    app.stop().await;
}

#[tokio::test]
async fn nobody_else_runs_reads_or_cancels_and_the_admin_and_a_grantee_only_read() {
    let app = started().await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let bob = app.user(&admin, "bob").await;
    let cat = app.user(&admin, "cat").await;
    let strategy = strategy_of(&app, &ann, "straddle", "NIFTY").await;
    let run = queued(&app, &ann, strategy).await;
    let body = run_body(strategy, "2026-09-01", "2026-10-29");
    for auth in [&bob, &admin] {
        let reply = post_run(&app, auth, body.clone()).await;
        assert_eq!(reply.status, 404, "{}", reply.text);
    }
    assert_eq!(builder_jobs(&app).await, 1);
    let path = format!("{RUNS}/{run}");
    let cancel = format!("{path}/cancel");
    assert_eq!(app.call(Method::GET, &path, &bob, None).await.status, 404);
    let shares = format!("{path}/shares");
    let share = json!({"grantee_username": "cat"});
    let shared = app.call(Method::POST, &shares, &ann, Some(share)).await;
    assert_eq!(shared.status, 201, "{}", shared.text);
    let as_grantee = app.call(Method::GET, &path, &cat, None).await;
    assert_eq!(as_grantee.status, 200, "{}", as_grantee.text);
    assert_eq!(as_grantee.body["shared_by"], "ann");
    let as_admin = app.call(Method::GET, &path, &admin, None).await;
    assert_eq!(as_admin.status, 200, "{}", as_admin.text);
    let audited: i64 = sqlx::query_scalar(
        "select count(*) from audit_events where action = 'admin_opened' and target_id = $1",
    )
    .bind(run.to_string())
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(audited, 1);
    for auth in [&bob, &cat, &admin] {
        let reply = app.call(Method::POST, &cancel, auth, None).await;
        assert_eq!(reply.status, 404, "{}", reply.text);
    }
    assert_eq!(statuses(&app, run).await.0, "queued");
    let bobs = app.call(Method::GET, RUNS, &bob, None).await;
    assert_eq!(bobs.body["items"], json!([]));
    let ann_id = caller_of(&app, "ann").await.id;
    let named = format!("{RUNS}?owner_id={ann_id}");
    assert_eq!(app.call(Method::GET, &named, &bob, None).await.status, 404);
    let by_admin = app.call(Method::GET, &named, &admin, None).await;
    assert_eq!(by_admin.body["items"][0]["id"], json!(run));
    app.stop().await;
}

#[tokio::test]
async fn a_queued_run_is_cancelled_with_its_job_a_running_one_is_asked_to_stop() {
    let app = started().await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, "straddle", "NIFTY").await;
    let run = queued(&app, &admin, strategy).await;
    let cancel = format!("{RUNS}/{run}/cancel");
    let reply = app.call(Method::POST, &cancel, &admin, None).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let (run_status, job_status, _) = statuses(&app, run).await;
    assert_eq!(
        (run_status.as_str(), job_status.as_str()),
        ("cancelled", "cancelled")
    );
    let again = app.call(Method::POST, &cancel, &admin, None).await;
    assert_eq!(
        (again.status, again.body["error"]["code"].as_str()),
        (409, Some("conflict"))
    );
    let running = queued(&app, &admin, strategy).await;
    sqlx::query("update runs set status = 'running' where id = $1")
        .bind(running)
        .execute(&app.pool)
        .await
        .unwrap();
    sqlx::query("update jobs set status = 'running' where target->>'run_id' = $1")
        .bind(running.to_string())
        .execute(&app.pool)
        .await
        .unwrap();
    let path = format!("{RUNS}/{running}/cancel");
    let reply = app.call(Method::POST, &path, &admin, None).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    let asked = statuses(&app, running).await;
    assert_eq!(asked, ("running".to_string(), "running".to_string(), true));
    app.stop().await;
}

#[tokio::test]
async fn a_run_claimed_but_not_started_is_cancelled_at_once_with_its_job() {
    let app = started().await;
    let admin = app.admin().await;
    let strategy = strategy_of(&app, &admin, "straddle", "NIFTY").await;
    let run = queued(&app, &admin, strategy).await;
    let job: Uuid = sqlx::query_scalar("select id from jobs where target->>'run_id' = $1")
        .bind(run.to_string())
        .fetch_one(&app.pool)
        .await
        .unwrap();
    claimed_elsewhere(&app.pool, job, app.clock.now()).await;
    let path = format!("{RUNS}/{run}/cancel");
    let reply = app.call(Method::POST, &path, &admin, None).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    assert_eq!(reply.body["cancelled"], true, "{}", reply.text);
    let (run_status, job_status, _) = statuses(&app, run).await;
    assert_eq!(
        (run_status.as_str(), job_status.as_str()),
        ("cancelled", "cancelled")
    );
    app.stop().await;
}
