use crate::app::{Auth, Reply, TestApp};
use crate::isolation::caller_of;
use crate::runs::{post_run, run_body, strategy_of};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use std::path::{Path, PathBuf};
use std::time::Duration as Wait;
use time::Duration;
use uuid::Uuid;

pub struct Work {
    pub app: TestApp,
    pub admin: Auth,
    pub owner: Auth,
    pub owner_id: Uuid,
    pub strategy: Uuid,
}

pub struct Ready {
    pub work: Work,
    pub run: Uuid,
}

pub async fn work(app: TestApp) -> Work {
    let admin = app.admin().await;
    let owner = app.user(&admin, "ann").await;
    let owner_id = caller_of(&app, "ann").await.id;
    let strategy = strategy_of(&app, &owner, "straddle", "NIFTY").await;
    Work {
        app,
        admin,
        owner,
        owner_id,
        strategy,
    }
}

pub async fn queued() -> Work {
    work(crate::runs::started().await).await
}

pub async fn archived() -> Work {
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples");
    work(TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(archive.to_str().unwrap()))]).await).await
}

pub async fn finished(work: Work, body: Value) -> Ready {
    let response = post_run(&work.app, &work.owner, body).await;
    assert_eq!(response.status, 202, "{}", response.text);
    let run = response.body["run_id"].as_str().unwrap().parse().unwrap();
    tokio::time::timeout(Wait::from_secs(30), async {
        loop {
            let status: String = sqlx::query_scalar("select status from runs where id = $1")
                .bind(run)
                .fetch_one(&work.app.pool)
                .await
                .unwrap();
            if status == "done" {
                break;
            }
            assert_ne!(status, "failed");
            tokio::time::sleep(Wait::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    work.app.clock.advance(Duration::minutes(1));
    Ready { work, run }
}

pub async fn ready() -> Ready {
    let work = archived().await;
    let body = run_body(work.strategy, "2026-10-26", "2026-10-28");
    finished(work, body).await
}

pub async fn quiet() -> Ready {
    let ready = crate::attribution_follow::settled_ready().await;
    sqlx::query("update settings set value = '0' where key = 'max_jobs_per_user'")
        .execute(&ready.work.app.pool)
        .await
        .unwrap();
    ready.work.app.clock.advance(Duration::minutes(1));
    ready
}

pub async fn create(work: &Work, auth: &Auth) -> Reply {
    post_run(
        &work.app,
        auth,
        run_body(work.strategy, "2026-09-01", "2026-10-29"),
    )
    .await
}

pub async fn setting(work: &Work, key: &str, value: Value) {
    let response = work
        .app
        .call(
            Method::PUT,
            &format!("/api/v1/admin/settings/{key}"),
            &work.admin,
            Some(json!({"value": value})),
        )
        .await;
    assert_eq!(response.status, 200, "{}", response.text);
}

pub async fn seed_jobs(work: &Work, owner: Uuid, count: usize, status: &str) {
    let created = work.app.clock.now()
        - if status == "queued" {
            Duration::minutes(2)
        } else {
            Duration::ZERO
        };
    for _ in 0..count {
        sqlx::query(
            "insert into jobs (id, owner_id, kind, target, status, created_at) \
            values ($1, $2, 'analysis', $3, $4, $5)",
        )
        .bind(Uuid::now_v7())
        .bind(owner)
        .bind(json!({"analysis_id": Uuid::now_v7()}))
        .bind(status)
        .bind(created)
        .execute(&work.app.pool)
        .await
        .unwrap();
    }
}

pub const OUTSIDE_THE_WINDOW: [&str; 2] = ["2025-02-26", "2026-12-25"];

pub async fn nse_holidays(work: &Work, dates: &[&str]) {
    for date in dates {
        sqlx::query(
            "insert into exchange_holidays (date, exchange, description, source, entered_by, \
             entered_at) values ($1::date, 'NSE', 'test', 'test', $2, now())",
        )
        .bind(date)
        .bind(work.owner_id)
        .execute(&work.app.pool)
        .await
        .unwrap();
    }
}

pub async fn quota(work: &Work, value: Option<i64>) {
    sqlx::query("update users set storage_quota_bytes = $2 where id = $1")
        .bind(work.owner_id)
        .bind(value)
        .execute(&work.app.pool)
        .await
        .unwrap();
}

pub async fn usage(work: &Work, value: i64) {
    sqlx::query("update runs set results_bytes = $2 where owner_id = $1")
        .bind(work.owner_id)
        .bind(value)
        .execute(&work.app.pool)
        .await
        .unwrap();
}

pub async fn bytes(work: &Work) -> i64 {
    sqlx::query_scalar(
        "select coalesce(sum(results_bytes), 0)::bigint from runs where owner_id = $1",
    )
    .bind(work.owner_id)
    .fetch_one(&work.app.pool)
    .await
    .unwrap()
}

pub async fn counts(work: &Work) -> (i64, i64, i64, i64) {
    sqlx::query_as(
        "select (select count(*) from runs where owner_id = $1), \
        (select count(*) from jobs where owner_id = $1), \
        (select count(*) from run_adjustments where owner_id = $1), \
        (select count(*) from trial_ledger where owner_id = $1)",
    )
    .bind(work.owner_id)
    .fetch_one(&work.app.pool)
    .await
    .unwrap()
}

pub fn error(reply: &Reply, status: u16, code: &str) {
    assert_eq!(
        (reply.status, reply.body["error"]["code"].as_str()),
        (status, Some(code)),
        "{}",
        reply.text
    );
    assert!(reply.body["error"]["message"].is_string());
}

pub fn request(work: &Work, auth: &Auth, path: &str, body: Value) -> reqwest::RequestBuilder {
    reqwest::Client::new()
        .post(work.app.url(path))
        .header(
            "cf-access-jwt-assertion",
            work.app.token(auth.email.as_ref().unwrap()),
        )
        .header(
            "cookie",
            format!("ssp_session={}", auth.cookie.as_ref().unwrap()),
        )
        .header("x-ssp-csrf", auth.csrf.as_ref().unwrap())
        .json(&body)
}

pub async fn send(request: reqwest::RequestBuilder) -> Reply {
    let response = request.send().await.unwrap();
    let status = response.status().as_u16();
    let headers = response.headers().clone();
    let text = response.text().await.unwrap();
    let body = serde_json::from_str(&text).unwrap();
    Reply {
        status,
        headers,
        text,
        body,
    }
}

pub fn adjustment(ready: &Ready, auth: &Auth, index: i64) -> reqwest::RequestBuilder {
    request(
        &ready.work,
        auth,
        &format!("/api/v1/runs/{}/adjustments", ready.run),
        json!({"settings": {"slippage_pct_ppb": index * 1_000}}),
    )
}

pub fn views(ready: &Ready) -> Vec<PathBuf> {
    let folder = ssp_app::jobs::builder::run_folder(
        ready.work.app.data_path(),
        ready.work.owner_id,
        ready.run,
    );
    std::fs::read_dir(folder.join("analysis"))
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect()
}

pub async fn refuse_jobs(work: &Work) {
    sqlx::raw_sql(
        "create function refuse_jobs() returns trigger language plpgsql as $$ begin \
        raise exception 'test job admission rollback'; end $$; create trigger refuse_jobs \
        before insert on jobs for each row execute function refuse_jobs()",
    )
    .execute(&work.app.pool)
    .await
    .unwrap();
}

pub async fn allow_jobs(work: &Work) {
    sqlx::query("drop trigger refuse_jobs on jobs")
        .execute(&work.app.pool)
        .await
        .unwrap();
}
