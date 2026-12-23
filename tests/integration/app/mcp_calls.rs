use crate::app::TestApp;
use crate::mcp::{CLIENT_ID, connected, enable, service_jwt, tool};
use rmcp::ClientLifecycleMode;
use serde_json::{Value, json};
use uuid::Uuid;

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
