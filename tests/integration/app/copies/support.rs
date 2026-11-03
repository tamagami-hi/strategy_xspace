use crate::app::{Auth, Reply, TestApp};
use crate::isolation::{caller_of, insert_run};
use crate::strategy::{STRATEGIES, create, example_a};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::db::caller::Caller;
use uuid::Uuid;

pub struct World {
    pub app: TestApp,
    pub alice: (Auth, Caller),
    pub bob: (Auth, Caller),
    pub grace: (Auth, Caller),
    pub admin: (Auth, Caller),
    pub source: Uuid,
}

pub async fn world() -> World {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let alice = app.user(&admin, "alice").await;
    let bob = app.user(&admin, "bob").await;
    let grace = app.user(&admin, "grace").await;
    let created = create(&app, &alice, "straddle", example_a()).await;
    assert_eq!(created.status, 201, "{}", created.text);
    let source = created.body["id"].as_str().unwrap().parse().unwrap();
    World {
        alice: (alice, caller_of(&app, "alice").await),
        bob: (bob, caller_of(&app, "bob").await),
        grace: (grace, caller_of(&app, "grace").await),
        admin: (admin, caller_of(&app, "admin").await),
        app,
        source,
    }
}

pub fn code(reply: &Reply) -> (u16, Option<&str>) {
    (reply.status, reply.body["error"]["code"].as_str())
}

pub fn copied_id(reply: &Reply) -> Uuid {
    reply.body["strategy_id"].as_str().unwrap().parse().unwrap()
}

pub fn provenance(source: Uuid, version: i32, username: Option<&str>) -> Value {
    json!({"strategy_id": source, "version": version, "owner_username": username})
}

pub async fn copy(
    app: &TestApp,
    auth: &Auth,
    source: Uuid,
    grantee: &str,
    version: Option<i32>,
) -> Reply {
    let mut body = json!({"grantee_username": grantee});
    if let Some(version) = version {
        body["version"] = json!(version);
    }
    app.call(
        Method::POST,
        &format!("{STRATEGIES}/{source}/copy"),
        auth,
        Some(body),
    )
    .await
}

pub async fn read(app: &TestApp, auth: &Auth, id: Uuid) -> Reply {
    app.call(Method::GET, &format!("{STRATEGIES}/{id}"), auth, None)
        .await
}

pub async fn version(app: &TestApp, auth: &Auth, id: Uuid, version: i32) -> Reply {
    app.call(
        Method::GET,
        &format!("{STRATEGIES}/{id}/versions/{version}"),
        auth,
        None,
    )
    .await
}

pub async fn source_record(app: &TestApp, id: Uuid) -> Value {
    sqlx::query_scalar(
        "select to_jsonb(s) || jsonb_build_object('versions', \
         (select jsonb_agg(to_jsonb(v) order by version) from strategy_versions v \
          where v.strategy_id = s.id)) from strategies s where s.id = $1",
    )
    .bind(id)
    .fetch_one(&app.pool)
    .await
    .unwrap()
}

pub async fn rows(app: &TestApp, table: &str) -> Value {
    let query = format!(
        "select coalesce(jsonb_agg(to_jsonb(r) order by to_jsonb(r)::text), '[]'::jsonb) from {table} r",
    );
    sqlx::query_scalar(sqlx::AssertSqlSafe(query))
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

pub async fn related(app: &TestApp) -> Value {
    let mut result = json!({});
    for table in [
        "runs",
        "sweeps",
        "trial_ledger",
        "family_trial_counts",
        "holdouts",
        "shares",
        "analyses",
    ] {
        result[table] = rows(app, table).await;
    }
    result
}

pub async fn snapshot(app: &TestApp) -> Value {
    let mut result = related(app).await;
    for table in ["strategies", "strategy_versions"] {
        result[table] = rows(app, table).await;
    }
    result
}

pub async fn version_metadata(app: &TestApp, id: Uuid) -> Vec<(i32, Uuid, Uuid, Value, i32)> {
    sqlx::query_as(
        "select version, owner_id, created_by, spec, schema_version from strategy_versions \
         where strategy_id = $1 order by version",
    )
    .bind(id)
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

pub async fn seed_research(world: &World) {
    let run = insert_run(&world.app, world.alice.1.id, world.source, "source run").await;
    let share = world
        .app
        .call(
            Method::POST,
            &format!("/api/v1/runs/{run}/shares"),
            &world.alice.0,
            Some(json!({"grantee_username": "grace"})),
        )
        .await;
    assert_eq!(share.status, 201, "{}", share.text);
    sqlx::query(
        "insert into trial_ledger (id, owner_id, strategy_id, from_date, to_date, data_mode, \
         source, run_id, daily_path) values ($1, $2, $3, '2026-10-01', '2026-10-29', \
         'per_second', 'run', $4, 'source-only/daily.parquet')",
    )
    .bind(Uuid::now_v7())
    .bind(world.alice.1.id)
    .bind(world.source)
    .bind(run)
    .execute(&world.app.pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into family_trial_counts (strategy_id, from_date, to_date, data_mode, owner_id, \
         trials_total) values ($1, '2026-10-01', '2026-10-29', 'per_second', $2, 1)",
    )
    .bind(world.source)
    .bind(world.alice.1.id)
    .execute(&world.app.pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into holdouts (id, owner_id, strategy_id, from_date, to_date, locked_at) \
         values ($1, $2, $3, '2026-10-30', '2026-11-30', now())",
    )
    .bind(Uuid::now_v7())
    .bind(world.alice.1.id)
    .bind(world.source)
    .execute(&world.app.pool)
    .await
    .unwrap();
}
