use crate::app::{Auth, TestApp};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use ssp_app::jobs::queue::{self, Kind};
use std::path::{Path, PathBuf};
use std::time::Duration as Wait;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

const FRIDAY_10: OffsetDateTime = datetime!(2026-10-30 10:00 +05:30);

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/archive")
}

fn ms(at: OffsetDateTime) -> i64 {
    at.unix_timestamp() * 1000
}

async fn enqueue(app: &TestApp, owner: Uuid) -> Uuid {
    let mut connection = app.pool.acquire().await.unwrap();
    let now = app.clock.now();
    let target = json!({"run_id": Uuid::now_v7()});
    queue::enqueue(&mut connection, Some(owner), Kind::BuilderRun, &target, now)
        .await
        .unwrap()
        .id
}

async fn user_id(app: &TestApp, username: &str) -> Uuid {
    sqlx::query_scalar("select id from users where username = $1")
        .bind(username)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

async fn registry_checks(app: &TestApp) -> Vec<(Value, String, Option<Value>)> {
    sqlx::query_as(
        "select target, status, progress from jobs where kind = 'registry_check' order by created_at, id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

async fn until<T>(mut probe: impl AsyncFnMut() -> Option<T>) -> T {
    let deadline = tokio::time::Instant::now() + Wait::from_secs(10);
    loop {
        if let Some(found) = probe().await {
            return found;
        }
        assert!(tokio::time::Instant::now() < deadline, "gave up waiting");
        tokio::time::sleep(Wait::from_millis(20)).await;
    }
}

#[tokio::test]
async fn with_the_hold_on_market_status_reports_the_hold_and_when_queued_work_starts() {
    let app = TestApp::start_held(FRIDAY_10, &[]).await;
    let admin = app.admin().await;
    let user = app.user(&admin, "ann").await;
    enqueue(&app, user_id(&app, "ann").await).await;
    let mut connection = app.pool.acquire().await.unwrap();
    let system = Kind::RegistryCheck;
    let now = app.clock.now();
    queue::enqueue(&mut connection, None, system, &json!({}), now)
        .await
        .unwrap();
    drop(connection);
    let status = app
        .call(Method::GET, "/api/v1/market/status", &user, None)
        .await;
    assert_eq!(status.status, 200, "{}", status.text);
    let close = datetime!(2026-10-30 15:40 +05:30);
    assert_eq!(
        status.body,
        json!({
            "trading_day": true, "session_open": true,
            "opens_ts": ms(datetime!(2026-10-30 09:15 +05:30)), "closes_ts": ms(close),
            "hold_on": true, "work_held": true,
            "held_jobs": 1, "queued_work_starts_ts": ms(close), "holidays_entered": false,
        })
    );
    let everyone = app
        .call(Method::GET, "/api/v1/market/status", &admin, None)
        .await;
    assert_eq!(everyone.body["held_jobs"], 2);
    app.clock.advance(Duration::hours(6));
    let after = app
        .call(Method::GET, "/api/v1/market/status", &user, None)
        .await;
    assert_eq!(after.body["session_open"], false);
    assert_eq!(after.body["held_jobs"], 0);
    assert_eq!(after.body["queued_work_starts_ts"], Value::Null);
    app.stop().await;
}

#[tokio::test]
async fn a_weekend_has_no_session_and_a_holiday_row_counts_as_entered() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    sqlx::query(
        "insert into exchange_holidays (date, exchange, description, source, entered_by, \
         entered_at) select '2026-11-09', 'NSE', 'test', 'test', id, now() from users",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    let status = app
        .call(Method::GET, "/api/v1/market/status", &admin, None)
        .await;
    assert_eq!(status.body["trading_day"], false);
    assert_eq!(status.body["session_open"], false);
    assert_eq!(status.body["opens_ts"], Value::Null);
    assert_eq!(status.body["holidays_entered"], true);
    app.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_the_jobs_route_lists_only_the_callers_own_jobs() {
    let app = TestApp::start_held(FRIDAY_10, &[]).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let ben = app.user(&admin, "ben").await;
    let (ann_id, ben_id) = (user_id(&app, "ann").await, user_id(&app, "ben").await);
    let first = enqueue(&app, ann_id).await;
    enqueue(&app, ann_id).await;
    enqueue(&app, ben_id).await;
    let listed = app.call(Method::GET, "/api/v1/jobs", &ann, None).await;
    assert_eq!(listed.status, 200, "{}", listed.text);
    assert_eq!(listed.body["total"], 2);
    let items = listed.body["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    for item in items {
        let id: Uuid = item["job_id"].as_str().unwrap().parse().unwrap();
        let owner: Option<Uuid> = sqlx::query_scalar("select owner_id from jobs where id = $1")
            .bind(id)
            .fetch_one(&app.pool)
            .await
            .unwrap();
        assert_eq!(owner, Some(ann_id));
    }
    let job = &listed.body["items"][0];
    assert_eq!(job["job_id"], first.to_string());
    assert_eq!(job["kind"], "builder_run");
    assert_eq!(job["status"], "queued");
    assert_eq!(
        job["starts_after_ts"],
        ms(datetime!(2026-10-30 15:40 +05:30))
    );
    assert_eq!(job["reason"], Value::Null);
    let bens = app.call(Method::GET, "/api/v1/jobs", &ben, None).await;
    assert_eq!(bens.body["total"], 1);
    let done = app
        .call(Method::GET, "/api/v1/jobs?status=done", &ann, None)
        .await;
    assert_eq!(done.body["items"], json!([]));
    app.stop().await;
}

#[derive(Debug, PartialEq)]
enum Next {
    Job(Value),
    Ended,
    Silent,
}

struct Events {
    response: reqwest::Response,
    buffer: String,
}

impl Events {
    async fn open(app: &TestApp, auth: &Auth) -> Self {
        let response = reqwest::Client::new()
            .get(app.url("/api/v1/jobs/stream"))
            .header(
                "cf-access-jwt-assertion",
                app.token(auth.email.as_deref().unwrap()),
            )
            .header(
                "cookie",
                format!("ssp_session={}", auth.cookie.as_deref().unwrap()),
            )
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), 200);
        assert_eq!(response.headers()["content-type"], "text/event-stream");
        Self {
            response,
            buffer: String::new(),
        }
    }

    async fn next(&mut self, within: Wait) -> Next {
        let deadline = tokio::time::Instant::now() + within;
        loop {
            if let Some(end) = self.buffer.find("\n\n") {
                let block: String = self.buffer.drain(..end + 2).collect();
                if block.contains("event: job") {
                    let data = block.lines().find_map(|line| line.strip_prefix("data: "));
                    return Next::Job(serde_json::from_str(data.unwrap()).unwrap());
                }
                continue;
            }
            let left = deadline.saturating_duration_since(tokio::time::Instant::now());
            match tokio::time::timeout(left, self.response.chunk()).await {
                Ok(Ok(Some(chunk))) => self.buffer.push_str(&String::from_utf8_lossy(&chunk)),
                Ok(Ok(None)) | Ok(Err(_)) => return Next::Ended,
                Err(_) => return Next::Silent,
            }
        }
    }

    async fn job(&mut self) -> Value {
        match self.next(Wait::from_secs(3)).await {
            Next::Job(job) => job,
            other => panic!("no job event: {other:?}"),
        }
    }
}

#[tokio::test]
async fn with_the_hold_on_the_job_stream_sends_the_callers_job_changes_and_ends_with_the_session() {
    let app = TestApp::start_held(FRIDAY_10, &[]).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    app.user(&admin, "ben").await;
    let (ann_id, ben_id) = (user_id(&app, "ann").await, user_id(&app, "ben").await);
    let job = enqueue(&app, ann_id).await;
    let mut events = Events::open(&app, &ann).await;
    let first = events.job().await;
    assert_eq!(first["job_id"], job.to_string());
    assert_eq!(first["status"], "queued");
    assert_eq!(
        first["starts_after_ts"],
        ms(datetime!(2026-10-30 15:40 +05:30))
    );
    enqueue(&app, ben_id).await;
    sqlx::query("update jobs set status = 'done', finished_at = now() where id = $1")
        .bind(job)
        .execute(&app.pool)
        .await
        .unwrap();
    let changed = events.job().await;
    assert_eq!(changed["job_id"], job.to_string());
    assert_eq!(changed["status"], "done");
    assert_eq!(events.next(Wait::from_millis(1500)).await, Next::Silent);
    app.call(Method::POST, "/api/v1/auth/logout", &ann, None)
        .await;
    assert_eq!(events.next(Wait::from_secs(3)).await, Next::Ended);
    drop(events);
    app.stop().await;
}

#[tokio::test]
async fn registry_check_is_queued_at_start_and_registers_the_archive() {
    let fixtures = fixtures();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(fixtures.to_str().unwrap()))]).await;
    let checks = until(async || {
        let checks = registry_checks(&app).await;
        checks
            .iter()
            .all(|(_, status, _)| status == "done")
            .then_some(checks)
    })
    .await;
    assert_eq!(checks.len(), 1);
    let (target, _, progress) = &checks[0];
    assert_eq!(target, &json!({}));
    let progress = progress.as_ref().unwrap();
    assert_eq!(progress["indices_found"], true);
    assert_eq!(progress["source_days"], 5);
    assert_eq!(progress["new_keys"], 245);
    let log = app.data_path().join("registry/registry.v1.log");
    assert_eq!(std::fs::metadata(log).unwrap().len(), 28_516);
    app.stop().await;
}

async fn checks_settle(app: &TestApp, count: usize) -> Vec<(Value, String, Option<Value>)> {
    until(async || {
        let checks = registry_checks(app).await;
        let settled = checks.len() == count && checks.iter().all(|(_, status, _)| status == "done");
        settled.then_some(checks)
    })
    .await
}

#[tokio::test]
async fn with_the_hold_on_registry_check_is_queued_after_the_close_each_time_a_days_file_appears() {
    let archive = tempfile::tempdir().unwrap();
    for name in ["NIFTY", "SENSEX"] {
        std::fs::create_dir_all(archive.path().join("INDICES").join(name)).unwrap();
    }
    let at = datetime!(2026-10-29 15:39 +05:30);
    let root = archive.path().to_str().unwrap();
    let app = TestApp::start_held(at, &[("SSP_ARCHIVE_DIR", Some(root))]).await;
    tokio::time::sleep(Wait::from_millis(300)).await;
    assert_eq!(registry_checks(&app).await[0].1, "queued");
    app.clock.advance(Duration::minutes(2));
    checks_settle(&app, 1).await;
    tokio::time::sleep(Wait::from_millis(300)).await;
    assert_eq!(registry_checks(&app).await.len(), 1);
    let day = "2026-10-29.bin.zst";
    let nifty = fixtures().join("INDICES/NIFTY").join(day);
    std::fs::copy(nifty, archive.path().join("INDICES/NIFTY").join(day)).unwrap();
    app.clock.advance(Duration::minutes(1));
    let checks = checks_settle(&app, 2).await;
    assert_eq!(checks[1].0, json!({"after_close": "2026-10-29"}));
    assert_eq!(checks[1].2.as_ref().unwrap()["source_days"], 1);
    let sensex = fixtures().join("../sensex/INDICES/SENSEX").join(day);
    std::fs::copy(sensex, archive.path().join("INDICES/SENSEX").join(day)).unwrap();
    app.clock.advance(Duration::minutes(1));
    let checks = checks_settle(&app, 3).await;
    let third = checks[2].2.as_ref().unwrap();
    assert_eq!(
        (
            third["source_days"].as_u64(),
            third["already_registered"].as_u64()
        ),
        (Some(1), Some(1))
    );
    app.clock.advance(Duration::minutes(1));
    tokio::time::sleep(Wait::from_millis(300)).await;
    assert_eq!(registry_checks(&app).await.len(), 3);
    app.stop().await;
}

#[tokio::test]
async fn with_the_hold_on_a_matrix_that_appears_after_the_chains_is_registered_the_same_day() {
    let archive = tempfile::tempdir().unwrap();
    let day = "2026-10-29.bin.zst";
    std::fs::create_dir_all(archive.path().join("INDICES/NIFTY")).unwrap();
    let at = datetime!(2026-10-29 15:39 +05:30);
    let root = archive.path().to_str().unwrap();
    let app = TestApp::start_held(at, &[("SSP_ARCHIVE_DIR", Some(root))]).await;
    app.clock.advance(Duration::minutes(2));
    checks_settle(&app, 1).await;
    tokio::time::sleep(Wait::from_millis(300)).await;
    let files = [
        ("archive", "INDICES/NIFTY"),
        ("matrix", "INDICES_FnO"),
        ("matrix", "STOCKS"),
    ];
    for (count, (kind, folder)) in (2..).zip(files) {
        let source = fixtures().join("..").join(kind).join(folder).join(day);
        let target = archive.path().join(folder);
        std::fs::create_dir_all(&target).unwrap();
        std::fs::copy(source, target.join(day)).unwrap();
        app.clock.advance(Duration::minutes(1));
        let checks = checks_settle(&app, count).await;
        let (target, _, progress) = &checks[count - 1];
        assert_eq!(target, &json!({"after_close": "2026-10-29"}));
        assert_eq!(progress.as_ref().unwrap()["source_days"], 1, "{folder}");
        tokio::time::sleep(Wait::from_millis(300)).await;
    }
    app.stop().await;
}
