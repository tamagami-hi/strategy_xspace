use crate::app::{Auth, Reply, TestApp};
use crate::isolation::World;
use reqwest::Method;
use serde_json::{Value, json};
use time::Duration;
use uuid::Uuid;

pub const DIRECTORY: &str = "/api/v1/users/directory";
pub const NOTICES: &str = "/api/v1/notifications";
pub const GIVEN: &str = "/api/v1/shares/given";
pub const ADMIN_SHARES: &str = "/api/v1/admin/shares";

pub async fn get(app: &TestApp, auth: &Auth, path: &str) -> Reply {
    app.call(Method::GET, path, auth, None).await
}

pub async fn notices(app: &TestApp, auth: &Auth, query: &str) -> Reply {
    let reply = get(app, auth, &format!("{NOTICES}{query}")).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply
}

pub fn kinds(reply: &Reply) -> Vec<String> {
    reply.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["kind"].as_str().unwrap().to_string())
        .collect()
}

pub async fn share(app: &TestApp, auth: &Auth, run: Uuid, grantee: &str) -> Reply {
    app.clock.advance(Duration::seconds(5));
    app.call(
        Method::POST,
        &format!("/api/v1/runs/{run}/shares"),
        auth,
        Some(json!({"grantee_username": grantee})),
    )
    .await
}

pub async fn give(app: &TestApp, auth: &Auth, strategy: Uuid, grantee: &str) -> Reply {
    app.clock.advance(Duration::seconds(5));
    app.call(
        Method::POST,
        &format!("/api/v1/strategies/{strategy}/copy"),
        auth,
        Some(json!({"grantee_username": grantee})),
    )
    .await
}

pub async fn stop(app: &TestApp, auth: &Auth, run: Uuid, grantee: Uuid) -> Reply {
    app.clock.advance(Duration::seconds(5));
    app.call(
        Method::DELETE,
        &format!("/api/v1/runs/{run}/shares/{grantee}"),
        auth,
        None,
    )
    .await
}

pub async fn admin_stop(app: &TestApp, auth: &Auth, run: Uuid, grantee: Uuid) -> Reply {
    app.clock.advance(Duration::seconds(5));
    app.call(
        Method::DELETE,
        &format!("{ADMIN_SHARES}/{run}/{grantee}"),
        auth,
        None,
    )
    .await
}

pub fn copy_id(reply: &Reply) -> Uuid {
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body["strategy_id"].as_str().unwrap().parse().unwrap()
}

pub fn ms(world: &World) -> i64 {
    world.app.clock.now_unix() * 1000
}

pub fn party(id: Uuid, username: &str) -> Value {
    json!({"id": id, "username": username})
}

pub async fn count(app: &TestApp, query: &'static str) -> i64 {
    sqlx::query_scalar(query)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}
