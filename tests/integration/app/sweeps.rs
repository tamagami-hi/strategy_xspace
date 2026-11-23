use crate::app::{Auth, Reply, TestApp};
use crate::market_read::claimed_elsewhere;
use crate::runs::run_body;
use crate::strategy::{create, edited};
use reqwest::Method;
use serde_json::{Value, json};
use std::path::Path;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

pub const SWEEPS: &str = "/api/v1/sweeps";
const FRIDAY_MORNING: OffsetDateTime = datetime!(2026-10-30 11:00:00 +05:30);
const SL_PCTS: [i64; 6] = [15, 20, 25, 30, 35, 40];

pub struct Held {
    pub app: TestApp,
    pub admin: Auth,
    pub ann: Auth,
    pub strategy: Uuid,
}

pub fn archive() -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/examples");
    root.to_str().unwrap().to_string()
}

async fn strategy(app: &TestApp, auth: &Auth, name: &str, spec: Value) -> Uuid {
    let reply = create(app, auth, name, spec).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body["id"].as_str().unwrap().parse().unwrap()
}

pub async fn held() -> Held {
    let root = archive();
    let app = TestApp::start_held(FRIDAY_MORNING, &[("SSP_ARCHIVE_DIR", Some(&root))]).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let strategy = strategy(&app, &ann, "swept", edited(|_| {})).await;
    Held {
        app,
        admin,
        ann,
        strategy,
    }
}

pub fn grid_body(strategy: Uuid) -> Value {
    let mut body = run_body(strategy, "2026-10-26", "2026-10-28");
    body["kind"] = json!("grid");
    body["objective"] = json!("net_pnl");
    body
}

fn random_body(strategy: Uuid, samples: u64, seed: Option<&str>) -> Value {
    let mut body = grid_body(strategy);
    body["kind"] = json!("random");
    body["samples"] = json!(samples);
    if let Some(seed) = seed {
        body["seed"] = json!(seed);
    }
    body
}

pub async fn post(app: &TestApp, auth: &Auth, body: Value) -> Reply {
    app.call(Method::POST, SWEEPS, auth, Some(body)).await
}

async fn asked(held: &Held, body: Value) -> String {
    let reply = post(&held.app, &held.ann, body).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    reply.body["sweep_id"].as_str().unwrap().to_string()
}

async fn read(held: &Held, id: &str) -> Reply {
    let path = format!("{SWEEPS}/{id}");
    held.app.call(Method::GET, &path, &held.ann, None).await
}

async fn trial_values(app: &TestApp, id: &str) -> Vec<i64> {
    let rows: Vec<Value> = sqlx::query_scalar(
        "select parameters from runs where sweep_id = $1 and kind = 'trial' order by trial_index",
    )
    .bind(id.parse::<Uuid>().unwrap())
    .fetch_all(&app.pool)
    .await
    .unwrap();
    rows.iter()
        .map(|row| row["sl_pct"].as_i64().unwrap())
        .collect()
}

#[tokio::test]
async fn a_grid_makes_one_trial_run_for_each_declared_value() {
    let held = held().await;
    let reply = post(&held.app, &held.ann, grid_body(held.strategy)).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    assert_eq!(reply.body["trials_total"], 6);
    assert!(reply.body["job_id"].is_string(), "{}", reply.text);
    assert!(reply.body["starts_after_ts"].is_i64(), "{}", reply.text);
    let id = reply.body["sweep_id"].as_str().unwrap();
    assert_eq!(trial_values(&held.app, id).await, SL_PCTS);
    let read = read(&held, id).await;
    assert_eq!(read.status, 200, "{}", read.text);
    assert_eq!(read.body["kind"], "grid");
    assert_eq!(read.body["search"], "grid");
    assert_eq!(read.body["status"], "queued");
    assert_eq!(read.body["objective"], "net_pnl");
    assert_eq!(read.body["strategy"]["id"], json!(held.strategy));
    assert_eq!(read.body["strategy"]["name"], "swept");
    assert_eq!(read.body["parameters"]["sl_pct"], json!(SL_PCTS));
    assert_eq!(read.body["trials_total"], 6);
    assert_eq!(read.body["trials_done"], 0);
    assert_eq!(read.body["lifetime_trials"], 0);
    assert_eq!(read.body["best_trial"], Value::Null);
    assert_eq!(read.body["analysis_id"], Value::Null);
    let runs = held
        .app
        .call(Method::GET, "/api/v1/runs", &held.ann, None)
        .await;
    assert_eq!(runs.body["items"], json!([]), "{}", runs.text);
    held.app.stop().await;
}

#[tokio::test]
async fn a_random_sweep_with_a_seed_draws_the_same_trials_twice() {
    let held = held().await;
    let first = asked(&held, random_body(held.strategy, 3, Some("12345"))).await;
    let second = asked(&held, random_body(held.strategy, 3, Some("12345"))).await;
    let drawn = trial_values(&held.app, &first).await;
    assert_eq!(drawn.len(), 3);
    assert_eq!(trial_values(&held.app, &second).await, drawn);
    let read = read(&held, &first).await;
    assert_eq!(read.body["seed"], "12345");
    assert_eq!(read.body["samples"], 3);
    let derived = asked(&held, random_body(held.strategy, 3, None)).await;
    let stored = self::read(&held, &derived).await;
    assert!(stored.body["seed"].as_str().unwrap().parse::<u64>().is_ok());
    held.app.stop().await;
}

#[tokio::test]
async fn a_body_naming_a_path_a_parameter_or_a_bad_field_is_refused() {
    let held = held().await;
    let strategy = held.strategy;
    let with = |key: &str, value: Value| {
        let mut body = grid_body(strategy);
        body[key] = value;
        body
    };
    for (body, status) in [
        (with("paths", json!(["/legs/0/stop_loss"])), 400),
        (with("parameters", json!({"sl_pct": [15]})), 400),
        (with("kind", json!("guess")), 400),
        (with("objective", json!("luck")), 400),
        (with("seed", json!("1")), 400),
        (with("samples", json!(2)), 400),
        (with("kind", json!("random")), 400),
        (random_body(strategy, 3, Some("x")), 400),
        (random_body(strategy, 7, None), 422),
        (with("strategy_id", json!(Uuid::now_v7())), 404),
    ] {
        let reply = post(&held.app, &held.ann, body.clone()).await;
        assert_eq!(reply.status, status, "{body}: {}", reply.text);
    }
    let jobs: i64 = sqlx::query_scalar("select count(*) from jobs where kind = 'sweep'")
        .fetch_one(&held.app.pool)
        .await
        .unwrap();
    assert_eq!(jobs, 0);
    held.app.stop().await;
}

#[tokio::test]
async fn more_trials_than_the_setting_allows_is_too_large() {
    let held = held().await;
    let path = "/api/v1/admin/settings/max_trials_per_sweep";
    let set = json!({"value": 5});
    let changed = held
        .app
        .call(Method::PUT, path, &held.admin, Some(set))
        .await;
    assert_eq!(changed.status, 200, "{}", changed.text);
    let reply = post(&held.app, &held.ann, grid_body(held.strategy)).await;
    assert_eq!(reply.status, 413, "{}", reply.text);
    assert_eq!(reply.body["error"]["code"], "too_large");
    held.app.stop().await;
}

#[tokio::test]
async fn a_parameter_under_an_intraday_slippage_is_held_and_not_counted() {
    let held = held().await;
    let spec = edited(|spec| {
        spec["parameters"]["slip"] = json!({"value": 0.5, "sweep": {"values": [0.5, 1]}});
        spec["slippage"]["pct_of_premium"] = json!({"param": "slip"});
    });
    let strategy = strategy(&held.app, &held.ann, "other", spec).await;
    let reply = post(&held.app, &held.ann, grid_body(strategy)).await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    assert_eq!(reply.body["trials_total"], 6, "{}", reply.text);
    held.app.stop().await;
}

#[tokio::test]
async fn a_strategy_with_nothing_to_sweep_is_refused() {
    let held = held().await;
    let spec = edited(|spec| spec["parameters"]["sl_pct"] = json!({"value": 25}));
    let strategy = strategy(&held.app, &held.ann, "other", spec).await;
    let reply = post(&held.app, &held.ann, grid_body(strategy)).await;
    assert_eq!(reply.status, 422, "{}", reply.text);
    assert_eq!(reply.body["error"]["details"][0]["problem"], "E_SWEEP");
    held.app.stop().await;
}

#[tokio::test]
async fn a_range_touching_a_locked_hold_out_is_refused() {
    let held = held().await;
    sqlx::query(
        "insert into holdouts (id, owner_id, strategy_id, from_date, to_date, locked_at) \
         select $1, owner_id, id, '2026-10-27', '2026-10-30', now() from strategies where id = $2",
    )
    .bind(Uuid::now_v7())
    .bind(held.strategy)
    .execute(&held.app.pool)
    .await
    .unwrap();
    let reply = post(&held.app, &held.ann, grid_body(held.strategy)).await;
    assert_eq!(reply.status, 409, "{}", reply.text);
    assert_eq!(reply.body["error"]["code"], "holdout_locked");
    held.app.stop().await;
}

#[tokio::test]
async fn a_sweep_is_the_owners_and_the_admins_alone() {
    let held = held().await;
    let id = asked(&held, grid_body(held.strategy)).await;
    let path = format!("{SWEEPS}/{id}");
    let bob = held.app.user(&held.admin, "bob").await;
    let app = &held.app;
    assert_eq!(app.call(Method::GET, &path, &bob, None).await.status, 404);
    let opened = app.call(Method::GET, &path, &held.admin, None).await;
    assert_eq!(opened.status, 200);
    assert_eq!(opened.body["owner"]["username"], "ann", "{}", opened.text);
    let cancel = format!("{path}/cancel");
    let refused = app.call(Method::POST, &cancel, &bob, Some(json!({}))).await;
    assert_eq!(refused.status, 404, "{}", refused.text);
    assert_eq!(
        app.call(Method::DELETE, &path, &bob, None).await.status,
        404
    );
    let mine = app.call(Method::GET, SWEEPS, &bob, None).await;
    assert_eq!(mine.body["items"], json!([]), "{}", mine.text);
    let path = format!("{SWEEPS}?strategy_id={}&limit=1", held.strategy);
    let listed = app.call(Method::GET, &path, &held.ann, None).await;
    assert_eq!(listed.body["items"][0]["id"], id, "{}", listed.text);
    assert_eq!(listed.body["items"][0]["lifetime_trials"], 0);
    held.app.stop().await;
}

#[tokio::test]
async fn a_queued_sweep_cancels_at_once_and_only_then_deletes() {
    let held = held().await;
    let id = asked(&held, grid_body(held.strategy)).await;
    let app = &held.app;
    let path = format!("{SWEEPS}/{id}");
    let early = app.call(Method::DELETE, &path, &held.ann, None).await;
    assert_eq!(early.status, 409, "{}", early.text);
    let cancel = format!("{path}/cancel");
    let cancelled = app
        .call(Method::POST, &cancel, &held.ann, Some(json!({})))
        .await;
    assert_eq!(cancelled.status, 202, "{}", cancelled.text);
    assert_eq!(cancelled.body["cancelled"], true);
    let read = self::read(&held, &id).await;
    assert_eq!(read.body["status"], "cancelled");
    let (bytes, statuses): (Option<i64>, Vec<String>) = (
        sqlx::query_scalar("select results_bytes from sweeps")
            .fetch_one(&app.pool)
            .await
            .unwrap(),
        sqlx::query_scalar("select distinct status from runs where kind = 'trial'")
            .fetch_all(&app.pool)
            .await
            .unwrap(),
    );
    assert_eq!(bytes, Some(0));
    assert_eq!(statuses, ["cancelled"]);
    let again = app
        .call(Method::POST, &cancel, &held.ann, Some(json!({})))
        .await;
    assert_eq!(again.status, 409, "{}", again.text);
    let deleted = app.call(Method::DELETE, &path, &held.ann, None).await;
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    assert_eq!(self::read(&held, &id).await.status, 404);
    let trials: i64 = sqlx::query_scalar("select count(*) from runs where kind = 'trial'")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(trials, 0);
    held.app.stop().await;
}

#[tokio::test]
async fn a_sweep_claimed_but_not_started_is_cancelled_at_once() {
    let held = held().await;
    let id = asked(&held, grid_body(held.strategy)).await;
    let app = &held.app;
    let job: Uuid = sqlx::query_scalar("select id from jobs where target->>'sweep_id' = $1")
        .bind(&id)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    claimed_elsewhere(&app.pool, job, FRIDAY_MORNING).await;
    let cancel = format!("{SWEEPS}/{id}/cancel");
    let reply = app
        .call(Method::POST, &cancel, &held.ann, Some(json!({})))
        .await;
    assert_eq!(reply.status, 202, "{}", reply.text);
    assert_eq!(reply.body["cancelled"], true, "{}", reply.text);
    assert_eq!(self::read(&held, &id).await.body["status"], "cancelled");
    held.app.stop().await;
}
