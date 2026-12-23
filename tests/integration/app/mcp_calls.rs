use crate::app::TestApp;
use crate::mcp::{CLIENT_ID, connected, enable, service_jwt, tool};
use crate::mcp_access::state_of;
use rmcp::ClientLifecycleMode;
use serde_json::{Value, json};
use ssp_app::auth::mcp::{McpCaller, McpGate};
use ssp_app::auth::session::{Client, SignedIn};
use ssp_app::db::sessions::SessionRow;
use ssp_app::db::{mcp_clients, users};
use ssp_app::mcp::call::{CallError, call};
use ssp_app::mcp::tools::{MARKET_STATUS, ToolError};
use ssp_app::mcp::turns::Turns;
use std::time::Duration;
use uuid::Uuid;

const BURST: usize = 40;

async fn calls(app: &TestApp) -> Vec<(String, Option<String>, String, Option<String>, Value)> {
    sqlx::query_as(
        "select actor_username, target_kind, target_id, access_email, detail from audit_events \
         where action = 'mcp_called' order by id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

#[tokio::test]
async fn each_call_writes_one_row_and_a_long_argument_is_logged_as_its_size() {
    let app = TestApp::start().await;
    let (_, row) = connected(&app).await;
    let client = crate::mcp::client(&app, ClientLifecycleMode::Initialize).await;
    client.list_tools(None).await.unwrap();
    let ok = tool(&client, "market_status", json!({})).await;
    assert_ne!(ok.is_error, Some(true));
    let long = "x".repeat(3000);
    let refused = tool(&client, "market_status", json!({"note": long})).await;
    assert_eq!(refused.is_error, Some(true));
    client.cancel().await.unwrap();
    let rows = calls(&app).await;
    assert_eq!(rows.len(), 2, "{rows:?}");
    let (actor, kind, target, email, detail) = &rows[0];
    assert_eq!(actor, "reader");
    assert_eq!(kind.as_deref(), Some("mcp_client"));
    assert_eq!(target.parse::<Uuid>().unwrap(), row);
    assert_eq!(email.as_deref(), Some("mcp:Laptop"));
    assert_eq!(detail["tool"], "market_status");
    assert_eq!(detail["arguments"], json!({}));
    assert_eq!(detail["outcome"], "ok");
    assert!(detail["code"].is_null());
    assert!(detail["ms"].is_u64() && detail["bytes"].as_u64().unwrap() > 0);
    let (_, _, _, _, detail) = &rows[1];
    assert_eq!(detail["outcome"], "error");
    assert_eq!(detail["code"], "bad_arguments");
    let bytes = detail["arguments"]["bytes"].as_u64().unwrap();
    assert!(bytes > 3000, "{detail}");
    let text = detail.to_string();
    assert!(
        !text.contains("xxxxxxxxxx"),
        "the argument itself was logged"
    );
    let admin = app.admin().await;
    let audit = app
        .call(
            reqwest::Method::GET,
            "/api/v1/admin/audit?action=mcp_called",
            &admin,
            None,
        )
        .await;
    assert_eq!(audit.status, 200, "{}", audit.text);
    assert_eq!(
        audit.body["items"][0]["target_name"], "Laptop",
        "{}",
        audit.text
    );
    app.stop().await;
}

async fn caller_of(app: &TestApp, row: Uuid) -> McpCaller {
    let client = mcp_clients::by_id(&app.pool, row).await.unwrap().unwrap();
    let user = users::by_id(&app.pool, client.user_id)
        .await
        .unwrap()
        .unwrap();
    let session = SessionRow {
        id_hash: row.as_bytes().to_vec(),
        user_id: user.id,
        csrf_token: String::new(),
        expires_at: app.clock.now_at(time::Duration::hours(1)),
        revoked_at: None,
    };
    let access_email = format!("mcp:{}", client.name);
    McpCaller {
        client,
        signed: SignedIn {
            user,
            session,
            access_email,
            client: Client::default(),
        },
    }
}

#[tokio::test]
async fn a_third_call_at_once_waits_for_a_place_and_is_busy_when_it_gets_none() {
    let app = TestApp::start().await;
    let (_, row) = connected(&app).await;
    let state = state_of(&app, McpGate::Development);
    let caller = caller_of(&app, row).await;
    let turns = Turns::waiting(Duration::from_millis(50));
    let first = turns.take(row).await.unwrap();
    let _second = turns.take(row).await.unwrap();
    let busy = call(&state, &turns, &caller, &MARKET_STATUS, json!({})).await;
    assert_eq!(busy, Err(CallError::Busy(1)));
    drop(first);
    let answered = call(&state, &turns, &caller, &MARKET_STATUS, json!({})).await;
    assert!(answered.is_ok(), "{answered:?}");
    app.stop().await;
}

#[tokio::test]
async fn a_connection_past_its_requests_a_second_is_busy_until_the_next_one() {
    let app = TestApp::start().await;
    let (_, row) = connected(&app).await;
    let state = state_of(&app, McpGate::Development);
    let caller = caller_of(&app, row).await;
    let turns = Turns::default();
    let wrong = || call(&state, &turns, &caller, &MARKET_STATUS, json!({"days": 1}));
    for _ in 0..BURST {
        let refused = wrong().await;
        assert!(
            matches!(&refused, Err(CallError::Tool(ToolError::BadArguments(_)))),
            "{refused:?}"
        );
    }
    assert_eq!(wrong().await, Err(CallError::Busy(1)));
    app.clock.advance(time::Duration::seconds(1));
    assert_ne!(wrong().await, Err(CallError::Busy(1)));
    app.stop().await;
}

#[tokio::test]
async fn a_tool_that_does_not_exist_is_a_protocol_error_and_still_writes_its_row() {
    let app = TestApp::start().await;
    connected(&app).await;
    let client = crate::mcp::client(&app, ClientLifecycleMode::Initialize).await;
    for name in ["start_run".to_string(), "x".repeat(3000)] {
        let refused = client
            .call_tool(rmcp::model::CallToolRequestParams::new(name))
            .await
            .unwrap_err();
        assert!(refused.to_string().contains("-32602"), "{refused}");
    }
    client.cancel().await.unwrap();
    let rows = calls(&app).await;
    assert_eq!(rows.len(), 2, "{rows:?}");
    let details: Vec<&Value> = rows.iter().map(|(_, _, _, _, detail)| detail).collect();
    assert_eq!(details[0]["tool"], "start_run");
    assert_eq!(details[1]["tool"], "a name of 3000 bytes");
    for detail in details {
        assert_eq!(detail["outcome"], "error");
        assert_eq!(detail["code"], "unknown_tool");
    }
    app.stop().await;
}

#[tokio::test]
async fn switching_mcp_off_refuses_the_next_call() {
    let app = TestApp::start().await;
    connected(&app).await;
    let client = crate::mcp::client(&app, ClientLifecycleMode::Initialize).await;
    enable(&app.pool, false).await;
    let refused = client
        .call_tool(rmcp::model::CallToolRequestParams::new("market_status"))
        .await;
    assert!(refused.is_err(), "{refused:?}");
    let raw = reqwest::Client::new()
        .post(app.url("/api/mcp"))
        .header("cf-access-jwt-assertion", service_jwt(&app, CLIENT_ID))
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .json(&json!({"jsonrpc": "2.0", "id": 1, "method": "tools/list"}))
        .send()
        .await
        .unwrap();
    assert_eq!(raw.status(), 403);
    let body: Value = raw.json().await.unwrap();
    assert_eq!(body["error"]["code"], "mcp_off");
    assert!(calls(&app).await.is_empty());
    app.stop().await;
}
