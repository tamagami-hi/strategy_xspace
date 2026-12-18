use crate::app::{Auth, Reply, TestApp};
use crate::isolation::{caller_of, insert_run, insert_strategy};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::jobs::queue::{self, Kind};
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const IN_SESSION: OffsetDateTime = datetime!(2026-10-29 10:00:00 +05:30);
const CLOSE: OffsetDateTime = datetime!(2026-10-29 15:40:00 +05:30);

fn code(reply: &Reply) -> (u16, Option<&str>) {
    (reply.status, reply.body["error"]["code"].as_str())
}

async fn job(app: &TestApp, owner: Option<Uuid>, kind: Kind, target: Value, age: i64) -> Uuid {
    let mut connection = app.pool.acquire().await.unwrap();
    let at = app.clock.now() - Duration::minutes(age);
    queue::enqueue(&mut connection, owner, kind, &target, at)
        .await
        .unwrap()
        .id
}

async fn status_of(app: &TestApp, table: &str, id: Uuid) -> String {
    let query = format!("select status from {table} where id = $1");
    sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .bind(id)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

async fn set_job_status(app: &TestApp, id: Uuid, status: &str) {
    sqlx::query("update jobs set status = $2 where id = $1")
        .bind(id)
        .bind(status)
        .execute(&app.pool)
        .await
        .unwrap();
}

async fn queued_run(app: &TestApp, owner: Uuid, name: &str, age: i64) -> (Uuid, Uuid) {
    let strategy = insert_strategy(app, owner, &format!("{name} strategy")).await;
    let run = insert_run(app, owner, strategy, name).await;
    sqlx::query("update runs set status = 'queued' where id = $1")
        .bind(run)
        .execute(&app.pool)
        .await
        .unwrap();
    let target = json!({ "run_id": run });
    (
        run,
        job(app, Some(owner), Kind::BuilderRun, target, age).await,
    )
}

async fn analysis(app: &TestApp, owner: Uuid, run: Uuid, age: i64) -> (Uuid, Uuid) {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into analyses (id, owner_id, subject_kind, subject_ids, kind, automatic, \
         parameters, seed, status, output_path) values ($1, $2, 'run', array[$3]::uuid[], 'full', \
         true, '{}', 1, 'queued', 'base')",
    )
    .bind(id)
    .bind(owner)
    .bind(run)
    .execute(&app.pool)
    .await
    .unwrap();
    let target = json!({ "analysis_id": id });
    (id, job(app, Some(owner), Kind::Analysis, target, age).await)
}

fn names(reply: &Reply, field: &str) -> Vec<Value> {
    reply.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item.pointer(field).cloned().unwrap_or(Value::Null))
        .collect()
}

#[tokio::test]
async fn with_the_hold_on_the_admin_lists_every_users_jobs_with_their_owner_and_when_held_ones_start()
 {
    let app = TestApp::start_held(IN_SESSION, &[]).await;
    let admin = app.admin().await;
    let alice = app.user(&admin, "alice").await;
    let bob_auth = app.user(&admin, "bob").await;
    let alice_id = caller_of(&app, "alice").await.id;
    let bob = caller_of(&app, "bob").await.id;
    let (run, first) = queued_run(&app, alice_id, "October", 30).await;
    let (_, second) = analysis(&app, bob, run, 20).await;
    let third = job(&app, None, Kind::MarketScan, json!({}), 10).await;
    set_job_status(&app, third, "done").await;
    let all = app
        .call(Method::GET, "/api/v1/admin/jobs", &admin, None)
        .await;
    assert_eq!(all.status, 200, "{}", all.text);
    assert_eq!(all.body["total"], 3);
    let ids: Vec<Value> = [first, second, third].iter().map(|id| json!(id)).collect();
    assert_eq!(names(&all, "/job_id"), ids);
    assert_eq!(
        names(&all, "/owner/username"),
        [json!("alice"), json!("bob"), Value::Null]
    );
    assert_eq!(
        names(&all, "/kind"),
        [
            json!("builder_run"),
            json!("analysis"),
            json!("market_scan")
        ]
    );
    assert_eq!(
        names(&all, "/name"),
        [
            json!("October"),
            json!("Full analysis of October"),
            Value::Null
        ]
    );
    let close = (CLOSE.unix_timestamp_nanos() / 1_000_000) as i64;
    assert_eq!(
        names(&all, "/starts_after_ts"),
        [json!(close), json!(close), Value::Null]
    );
    assert!(all.body["items"][0]["created_ts"].as_i64().unwrap() > 0);
    let queued = app
        .call(
            Method::GET,
            "/api/v1/admin/jobs?status=queued&limit=1",
            &admin,
            None,
        )
        .await;
    assert_eq!(queued.body["total"], 2);
    assert_eq!(names(&queued, "/job_id"), [json!(first)]);
    let cursor = queued.body["next_cursor"].as_str().unwrap();
    let path = format!("/api/v1/admin/jobs?status=queued&limit=1&cursor={cursor}");
    let next = app.call(Method::GET, &path, &admin, None).await;
    assert_eq!(names(&next, "/job_id"), [json!(second)]);
    assert!(next.body["next_cursor"].is_null());
    let mine = app
        .call(
            Method::GET,
            &format!("/api/v1/admin/jobs?owner_id={bob}"),
            &admin,
            None,
        )
        .await;
    assert_eq!(names(&mine, "/job_id"), [json!(second)]);
    for user in [&alice, &bob_auth] {
        let refused = app
            .call(Method::GET, "/api/v1/admin/jobs", user, None)
            .await;
        assert_eq!(code(&refused), (403, Some("forbidden")));
    }
    let bad = app
        .call(Method::GET, "/api/v1/admin/jobs?limit=0", &admin, None)
        .await;
    assert_eq!(code(&bad), (400, Some("validation_failed")));
    app.stop().await;
}

async fn cancel(app: &TestApp, auth: &Auth, job: Uuid) -> Reply {
    let path = format!("/api/v1/admin/jobs/{job}/cancel");
    app.call(Method::POST, &path, auth, None).await
}

#[tokio::test]
async fn the_admin_cancels_any_job_a_queued_one_at_once_with_its_row_and_a_running_one_is_asked() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let alice = app.user(&admin, "alice").await;
    let alice_id = caller_of(&app, "alice").await.id;
    let (run, queued) = queued_run(&app, alice_id, "October", 30).await;
    let at_once = cancel(&app, &admin, queued).await;
    assert_eq!(at_once.status, 202, "{}", at_once.text);
    assert_eq!(at_once.body, json!({"job_id": queued, "cancelled": true}));
    assert_eq!(status_of(&app, "jobs", queued).await, "cancelled");
    assert_eq!(status_of(&app, "runs", run).await, "cancelled");
    let (analysis_id, analysis_job) = analysis(&app, alice_id, run, 20).await;
    assert_eq!(cancel(&app, &admin, analysis_job).await.status, 202);
    assert_eq!(status_of(&app, "analyses", analysis_id).await, "cancelled");
    let (other_run, running) = queued_run(&app, alice_id, "November", 10).await;
    set_job_status(&app, running, "running").await;
    let asked = cancel(&app, &admin, running).await;
    assert_eq!(asked.status, 202, "{}", asked.text);
    assert_eq!(asked.body["cancelled"], false);
    let requested: (String, bool) =
        sqlx::query_as("select status, cancel_requested from jobs where id = $1")
            .bind(running)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(requested, ("running".to_string(), true));
    assert_eq!(status_of(&app, "runs", other_run).await, "queued");
    assert_eq!(
        code(&cancel(&app, &admin, queued).await),
        (409, Some("conflict"))
    );
    assert_eq!(
        code(&cancel(&app, &admin, Uuid::now_v7()).await),
        (404, Some("not_found"))
    );
    assert_eq!(
        code(&cancel(&app, &alice, running).await),
        (403, Some("forbidden"))
    );
    let events: Vec<(String, String, Value)> = sqlx::query_as(
        "select actor_username, target_id, detail from audit_events \
         where action = 'job_cancelled' order by id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    assert_eq!(events.len(), 3);
    assert_eq!(events[0].1, queued.to_string());
    assert_eq!(
        events[0].2,
        json!({"kind": "builder_run", "owner": "alice", "cancelled": true})
    );
    assert_eq!(events[2].2["cancelled"], false);
    app.stop().await;
}

#[tokio::test]
async fn usage_counts_each_users_storage_runs_sweeps_analyses_running_jobs_and_last_sign_in() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let _alice = app.user(&admin, "alice").await;
    app.create_user(&admin, "bob").await;
    let alice = caller_of(&app, "alice").await.id;
    let strategy = insert_strategy(&app, alice, "straddle").await;
    let first = insert_run(&app, alice, strategy, "September").await;
    let second = insert_run(&app, alice, strategy, "October").await;
    let trial = insert_run(&app, alice, strategy, "a trial").await;
    for (run, bytes, kind) in [
        (first, 1_000, "run"),
        (second, 2_500, "run"),
        (trial, 500, "trial"),
    ] {
        sqlx::query("update runs set results_bytes = $2, kind = $3 where id = $1")
            .bind(run)
            .bind(bytes as i64)
            .bind(kind)
            .execute(&app.pool)
            .await
            .unwrap();
    }
    sqlx::query(
        "insert into sweeps (id, owner_id, strategy_id, strategy_version, kind, search, \
         parameters, objective, run_fields, trials_total, trials_done, status) \
         values ($1, $2, $3, 1, 'grid', 'grid', '{}', 'net_pnl', '{}', 1, 0, 'queued')",
    )
    .bind(Uuid::now_v7())
    .bind(alice)
    .bind(strategy)
    .execute(&app.pool)
    .await
    .unwrap();
    let (_, running) = analysis(&app, alice, first, 5).await;
    set_job_status(&app, running, "running").await;
    let reply = app
        .call(Method::GET, "/api/v1/admin/usage", &admin, None)
        .await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let rows = reply.body["items"].as_array().unwrap();
    let row = |name: &str| {
        rows.iter()
            .find(|row| row["user"]["username"] == name)
            .unwrap_or_else(|| panic!("{name} is listed"))
            .clone()
    };
    assert_eq!(rows.len(), 3);
    let alice_row = row("alice");
    assert_eq!(alice_row["user"]["id"], alice.to_string());
    assert_eq!(alice_row["storage_bytes"], 4_000);
    assert_eq!(alice_row["runs"], 2);
    assert_eq!(alice_row["sweeps"], 1);
    assert_eq!(alice_row["analyses"], 1);
    assert_eq!(alice_row["running_jobs"], 1);
    assert!(alice_row["last_login_ts"].as_i64().unwrap() > 0);
    let bob_row = row("bob");
    for field in [
        "storage_bytes",
        "runs",
        "sweeps",
        "analyses",
        "running_jobs",
    ] {
        assert_eq!(bob_row[field], 0, "{field}");
    }
    assert!(bob_row["last_login_ts"].is_null());
    let user = app
        .login("alice", "alice's own password", "alice@example.com")
        .await;
    let refused = app
        .call(Method::GET, "/api/v1/admin/usage", &user, None)
        .await;
    assert_eq!(code(&refused), (403, Some("forbidden")));
    app.stop().await;
}
