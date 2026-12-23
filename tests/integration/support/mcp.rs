use crate::app::{Auth, TestApp};
use crate::keys::{Jwks, sign, team_pair};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

pub const MCP_AUDIENCE: &str = "mcp-audience-tag";
pub const CLIENT_ID: &str = "0123abcd.access";

pub fn service_claims(jwks: &Jwks, client_id: &str, now_unix: i64) -> Value {
    json!({
        "aud": [MCP_AUDIENCE], "iss": jwks.team_domain, "common_name": client_id,
        "sub": "", "exp": now_unix + 3600, "iat": now_unix - 5, "nbf": now_unix - 5,
        "type": "app",
    })
}

pub fn service_token(jwks: &Jwks, client_id: &str, now_unix: i64) -> String {
    sign(
        "team-key-1",
        team_pair(),
        &service_claims(jwks, client_id, now_unix),
    )
}

pub async fn user_id(pool: &PgPool, username: &str) -> Uuid {
    sqlx::query_scalar("select id from users where username = $1")
        .bind(username)
        .fetch_one(pool)
        .await
        .unwrap()
}

pub async fn enable(pool: &PgPool, on: bool) {
    sqlx::query(
        "insert into settings (key, value) values ('mcp_enabled', $1) \
         on conflict (key) do update set value = excluded.value",
    )
    .bind(sqlx::types::Json(serde_json::Value::Bool(on)))
    .execute(pool)
    .await
    .unwrap();
}

pub async fn register(pool: &PgPool, owner: Uuid, name: &str, client_id: &str) -> Uuid {
    let id = Uuid::now_v7();
    sqlx::query(
        "insert into mcp_clients (id, name, user_id, client_id, created_by, created_at) \
         values ($1, $2, $3, $4, $3, now())",
    )
    .bind(id)
    .bind(name)
    .bind(owner)
    .bind(client_id)
    .execute(pool)
    .await
    .unwrap();
    id
}

pub async fn revoke(pool: &PgPool, id: Uuid) {
    sqlx::query("update mcp_clients set revoked_at = now() where id = $1")
        .bind(id)
        .execute(pool)
        .await
        .unwrap();
}

pub async fn reader(app: &TestApp, username: &str) -> (Auth, Uuid) {
    let admin = app.admin().await;
    let auth = app.user(&admin, username).await;
    (auth, user_id(&app.pool, username).await)
}

pub fn service_jwt(app: &TestApp, client_id: &str) -> String {
    use ssp_app::clock::Clock;
    service_token(&app.jwks, client_id, app.clock.now().unix_timestamp())
}

pub async fn connected(app: &TestApp) -> (Auth, Uuid) {
    let (auth, owner) = reader(app, "reader").await;
    let row = register(&app.pool, owner, "Laptop", CLIENT_ID).await;
    enable(&app.pool, true).await;
    (auth, row)
}

pub type Client = rmcp::service::RunningService<rmcp::RoleClient, rmcp::model::ClientConfig>;

pub async fn client(app: &TestApp, lifecycle: rmcp::ClientLifecycleMode) -> Client {
    client_for(app, CLIENT_ID, lifecycle).await
}

pub async fn connect_as(app: &TestApp, username: &str, client_id: &str) -> Client {
    let owner = user_id(&app.pool, username).await;
    register(&app.pool, owner, username, client_id).await;
    enable(&app.pool, true).await;
    client_for(app, client_id, rmcp::ClientLifecycleMode::Initialize).await
}

pub async fn client_for(
    app: &TestApp,
    client_id: &str,
    lifecycle: rmcp::ClientLifecycleMode,
) -> Client {
    use rmcp::ClientServiceExt;
    use rmcp::transport::StreamableHttpClientTransport;
    use rmcp::transport::streamable_http_client::StreamableHttpClientTransportConfig;
    let headers = std::collections::HashMap::from([(
        axum::http::HeaderName::from_static("cf-access-jwt-assertion"),
        axum::http::HeaderValue::from_str(&service_jwt(app, client_id)).unwrap(),
    )]);
    let config =
        StreamableHttpClientTransportConfig::with_uri(app.url("/api/mcp")).custom_headers(headers);
    rmcp::model::ClientConfig::default()
        .serve_with_lifecycle(
            StreamableHttpClientTransport::from_config(config),
            lifecycle,
        )
        .await
        .unwrap()
}

pub fn text_of(result: &rmcp::model::CallToolResult) -> Value {
    match result.content.as_slice() {
        [rmcp::model::ContentBlock::Text(text)] => serde_json::from_str(&text.text).unwrap(),
        other => panic!("not one text block: {other:?}"),
    }
}

pub async fn tool(
    client: &Client,
    name: &'static str,
    arguments: Value,
) -> rmcp::model::CallToolResult {
    let mut params = rmcp::model::CallToolRequestParams::new(name);
    if let Value::Object(object) = arguments {
        params = params.with_arguments(object);
    }
    client.call_tool(params).await.unwrap()
}

pub async fn answer(client: &Client, name: &'static str, arguments: Value) -> Value {
    let result = tool(client, name, arguments).await;
    assert_ne!(result.is_error, Some(true), "{name}: {result:?}");
    text_of(&result)
}

pub async fn refusal(client: &Client, name: &'static str, arguments: Value) -> Value {
    let result = tool(client, name, arguments).await;
    assert_eq!(result.is_error, Some(true), "{name}: {result:?}");
    text_of(&result)
}

const HEADLINE: [&str; 7] = [
    "net_pnl",
    "trades",
    "win_rate",
    "max_drawdown",
    "sharpe",
    "trades_counted",
    "labels",
];

pub fn kept(value: &Value, names: &[&str]) -> Value {
    let Some(object) = value.as_object() else {
        return value.clone();
    };
    let named = object
        .iter()
        .filter(|(name, _)| names.contains(&name.as_str()));
    Value::Object(
        named
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect(),
    )
}

pub fn headline_of(metrics: &Value, also: &[&str]) -> Value {
    kept(metrics, &[&HEADLINE[..], also].concat())
}

pub fn headed(mut page: Value) -> Value {
    for item in page["items"].as_array_mut().unwrap() {
        item["metrics"] = headline_of(&item["metrics"], &[]);
    }
    page
}

pub fn without_left_out(mut answer: Value) -> Value {
    let left_out = answer.as_object_mut().unwrap().remove("left_out");
    let words = left_out.unwrap_or_else(|| panic!("{answer} says nothing it left out"));
    assert!(words.as_str().unwrap().contains("get_"), "{words}");
    answer
}
