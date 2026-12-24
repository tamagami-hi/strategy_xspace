use crate::app::{Auth, TestApp};
use crate::keys::{sign, team_pair};
use crate::mcp::{
    CLIENT_ID, client, connected, enable, register, revoke, service_claims, service_jwt, tool,
    user_id,
};
use crate::mcp_access::state_of;
use axum::body::Body;
use axum::http::Request;
use reqwest::Method;
use rmcp::ClientLifecycleMode;
use serde_json::{Value, json};
use ssp_app::auth::mcp::McpGate;
use ssp_app::clock::Clock;
use ssp_app::http::router;
use tower::ServiceExt;
use uuid::Uuid;

const CLIENTS: &str = "/api/v1/admin/mcp-clients";
const BURST: usize = 40;
const LISTED: usize = 100;

type Row = (Option<String>, Option<String>, Option<String>, Value);

async fn refusals(app: &TestApp) -> Vec<Row> {
    sqlx::query_as(
        "select target_kind, target_id, access_email, detail from audit_events \
         where action = 'mcp_refused' order by id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

async fn asked(app: &TestApp, jwt: Option<String>) -> (u16, String) {
    let mut request = reqwest::Client::new()
        .post(app.url("/api/mcp"))
        .header("accept", "application/json, text/event-stream")
        .json(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}));
    if let Some(jwt) = jwt {
        request = request.header("cf-access-jwt-assertion", jwt);
    }
    let reply = request.send().await.unwrap();
    let status = reply.status().as_u16();
    let body: Value = reply.json().await.unwrap();
    let code = body["error"]["code"].as_str().unwrap_or_default();
    (status, code.to_string())
}

async fn as_client(app: &TestApp, client_id: &str) -> (u16, String) {
    asked(app, Some(service_jwt(app, client_id))).await
}

async fn after_a_restart(app: &TestApp, client_id: &str) -> u16 {
    let folder = tempfile::tempdir().unwrap();
    let router = router(state_of(app, McpGate::Development), folder.path());
    let request = Request::post("/api/mcp").header("cf-access-client-id", client_id);
    let answered = router.oneshot(request.body(Body::empty()).unwrap()).await;
    answered.unwrap().status().as_u16()
}

async fn connection(app: &TestApp, admin: &Auth) -> Value {
    let listed = app.call(Method::GET, CLIENTS, admin, None).await;
    assert_eq!(listed.status, 200, "{}", listed.text);
    listed.body["items"][0].clone()
}

fn of(kind: &str, id: impl ToString, email: Option<&str>, detail: Value) -> Row {
    let (kind, id) = (kind.to_string(), id.to_string());
    (Some(kind), Some(id), email.map(str::to_string), detail)
}

#[tokio::test]
async fn a_busy_refusal_writes_no_row_so_the_day_s_count_is_of_calls() {
    let app = TestApp::start().await;
    connected(&app).await;
    let client = client(&app, ClientLifecycleMode::Initialize).await;
    for _ in 0..BURST {
        let answered = tool(&client, "market_status", json!({})).await;
        assert_ne!(answered.is_error, Some(true), "{answered:?}");
    }
    let busy = tool(&client, "market_status", json!({})).await;
    assert_eq!(crate::mcp::text_of(&busy)["error"]["code"], "busy");
    client.cancel().await.unwrap();
    let admin = app.admin().await;
    assert_eq!(connection(&app, &admin).await["calls_24h"], BURST);
    app.stop().await;
}

#[tokio::test]
async fn a_known_connection_s_refusals_are_recorded_once_an_hour_each_with_its_reason() {
    let app = TestApp::start().await;
    let (_, row) = connected(&app).await;
    let admin = app.admin().await;
    assert_eq!(connection(&app, &admin).await["last_refused"], Value::Null);
    enable(&app.pool, false).await;
    for _ in 0..3 {
        let refused = as_client(&app, CLIENT_ID).await;
        assert_eq!(refused, (403, "mcp_off".to_string()));
    }
    let detail = |reason: &str| json!({"reason": reason, "client_id": CLIENT_ID});
    let named = |reason: &str| of("mcp_client", row, Some("mcp:Laptop"), detail(reason));
    assert_eq!(after_a_restart(&app, CLIENT_ID).await, 403);
    assert_eq!(refusals(&app).await, [named("mcp_off")]);
    enable(&app.pool, true).await;
    revoke(&app.pool, row).await;
    app.clock.advance(time::Duration::minutes(20));
    for _ in 0..2 {
        let refused = as_client(&app, CLIENT_ID).await;
        assert_eq!(refused, (403, "mcp_unknown_client".to_string()));
    }
    let both = [named("mcp_off"), named("mcp_revoked")];
    assert_eq!(refusals(&app).await, both, "another reason is another row");
    app.clock.advance(time::Duration::minutes(59));
    as_client(&app, CLIENT_ID).await;
    assert_eq!(refusals(&app).await, both);
    assert_eq!(after_a_restart(&app, CLIENT_ID).await, 403);
    assert_eq!(refusals(&app).await, both);
    app.clock.advance(time::Duration::minutes(1));
    as_client(&app, CLIENT_ID).await;
    assert_eq!(refusals(&app).await.len(), 3);
    let shown = connection(&app, &admin).await;
    let at = app.clock.now().unix_timestamp() * 1000;
    let last = json!({"ts": at, "reason": "mcp_revoked"});
    assert_eq!(shown["last_refused"], last, "{shown}");
    assert_eq!(shown["calls_24h"], 0);
    let audit = "/api/v1/admin/audit?action=mcp_refused";
    let audit = app.call(Method::GET, audit, &admin, None).await;
    assert_eq!(audit.body["items"][0]["target_name"], "Laptop");
    assert_eq!(audit.body["items"][0]["address"], "127.0.0.1");
    app.stop().await;
}

#[tokio::test]
async fn an_unknown_caller_is_recorded_by_its_client_id_or_its_address_and_no_token_is_kept() {
    let app = TestApp::start().await;
    enable(&app.pool, true).await;
    for _ in 0..2 {
        let refused = as_client(&app, "someone-else.access").await;
        assert_eq!(refused, (403, "mcp_unknown_client".to_string()));
        assert_eq!(asked(&app, None).await, (401, "access_required".into()));
    }
    let unknown = json!({"reason": "mcp_unknown_client"});
    let first = [
        of("client_id", "someone-else.access", None, unknown.clone()),
        of(
            "address",
            "127.0.0.1",
            None,
            json!({"reason": "token_missing"}),
        ),
    ];
    assert_eq!(refusals(&app).await, first);
    app.clock.advance(time::Duration::hours(1));
    let at = app.clock.now().unix_timestamp();
    let mut claims = service_claims(&app.jwks, CLIENT_ID, at);
    claims["exp"] = json!(at - 3600);
    let expired = sign("team-key-1", team_pair(), &claims);
    let refused = asked(&app, Some(expired.clone())).await;
    assert_eq!(refused, (401, "access_required".to_string()));
    let secret = "ab".repeat(32);
    as_client(&app, &secret).await;
    app.clock.advance(time::Duration::hours(1));
    as_client(&app, &secret).await;
    as_client(&app, &"c".repeat(201)).await;
    let rows = refusals(&app).await;
    let by_address = |reason: &str| of("address", "127.0.0.1", None, json!({"reason": reason}));
    let unknown = by_address("mcp_unknown_client");
    let expected = [by_address("token_expired"), unknown.clone(), unknown];
    assert_eq!(
        rows[2..],
        expected,
        "a row a reason, then a row the next hour"
    );
    let kept: String = sqlx::query_scalar("select string_agg(a::text, ' ') from audit_events a")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(
        !kept.contains(&expired) && !kept.contains(&secret),
        "{kept}"
    );
    app.stop().await;
}

#[tokio::test]
async fn many_unknown_client_ids_leave_a_bounded_number_of_rows_and_hide_no_connection() {
    let app = TestApp::start().await;
    let (_, row) = connected(&app).await;
    revoke(&app.pool, row).await;
    for at in 0..LISTED + 5 {
        as_client(&app, &format!("{at}.access")).await;
    }
    let rows = refusals(&app).await;
    assert_eq!(rows.len(), LISTED + 1);
    let others = json!({"reason": "mcp_others"});
    let kind = Some("mcp_clients".to_string());
    assert_eq!(rows[LISTED], (kind, None, None, others));
    as_client(&app, CLIENT_ID).await;
    let rows = refusals(&app).await;
    assert_eq!(rows.len(), LISTED + 2);
    assert_eq!(rows[LISTED + 1].1, Some(row.to_string()));
    app.stop().await;
}

#[tokio::test]
async fn a_disabled_user_s_connection_and_a_client_id_registered_again_are_named_as_they_are_now() {
    let app = TestApp::start().await;
    let (_, old) = connected(&app).await;
    revoke(&app.pool, old).await;
    let owner = user_id(&app.pool, "reader").await;
    let new: Uuid = register(&app.pool, owner, "Desk", CLIENT_ID).await;
    sqlx::query("update users set active = false where id = $1")
        .bind(owner)
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(as_client(&app, CLIENT_ID).await.1, "account_disabled");
    let detail = json!({"reason": "account_disabled", "client_id": CLIENT_ID});
    assert_eq!(
        refusals(&app).await,
        [of("mcp_client", new, Some("mcp:Desk"), detail)]
    );
    app.stop().await;
}
