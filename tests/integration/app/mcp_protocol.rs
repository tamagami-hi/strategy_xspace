use crate::app::TestApp;
use crate::mcp::{CLIENT_ID, connected, service_jwt, text_of, tool};
use reqwest::Method;
use rmcp::ClientLifecycleMode;
use rmcp::model::ProtocolVersion;
use serde_json::{Value, json};
use std::time::{Duration, Instant};

fn post(app: &TestApp, body: &Value) -> reqwest::RequestBuilder {
    reqwest::Client::new()
        .post(app.url("/api/mcp"))
        .header("cf-access-jwt-assertion", service_jwt(app, CLIENT_ID))
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", "2025-11-25")
        .json(body)
}

fn initialize() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
        "protocolVersion": "2025-11-25", "capabilities": {},
        "clientInfo": {"name": "test", "version": "1"}}})
}

#[tokio::test]
async fn the_newest_revision_discovers_lists_and_calls_market_status() {
    let app = TestApp::start().await;
    let (reader, _) = connected(&app).await;
    let client = crate::mcp::client(
        &app,
        ClientLifecycleMode::Discover {
            preferred_versions: vec![ProtocolVersion::V_2026_07_28],
        },
    )
    .await;
    let tools = client.list_tools(None).await.unwrap();
    let names: Vec<&str> = tools.tools.iter().map(|tool| tool.name.as_ref()).collect();
    assert!(names.contains(&"market_status"), "{names:?}");
    let listed = tools
        .tools
        .iter()
        .find(|tool| tool.name == "market_status")
        .unwrap();
    assert_eq!(
        listed.annotations.as_ref().unwrap().read_only_hint,
        Some(true)
    );
    let result = tool(&client, "market_status", json!({})).await;
    assert_ne!(result.is_error, Some(true), "{result:?}");
    assert!(result.structured_content.is_none());
    let route = app
        .call(Method::GET, "/api/v1/market/status", &reader, None)
        .await;
    assert_eq!(route.status, 200, "{}", route.text);
    assert_eq!(text_of(&result), route.body);
    client.cancel().await.unwrap();
    app.stop().await;
}

#[tokio::test]
async fn the_older_revision_initializes_and_no_answer_holds_a_session() {
    let app = TestApp::start().await;
    connected(&app).await;
    let client = crate::mcp::client(&app, ClientLifecycleMode::Initialize).await;
    let result = tool(&client, "market_status", json!({})).await;
    assert_ne!(result.is_error, Some(true), "{result:?}");
    client.cancel().await.unwrap();
    let response = post(&app, &initialize()).send().await.unwrap();
    assert_eq!(response.status(), 200);
    assert!(response.headers().get("mcp-session-id").is_none());
    app.stop().await;
}

#[tokio::test]
async fn host_origin_method_size_and_listen_are_answered_as_planned() {
    let app = TestApp::start().await;
    connected(&app).await;
    let public = post(&app, &initialize())
        .header("host", "strategyspace.example.com")
        .send()
        .await
        .unwrap();
    assert_eq!(public.status(), 200);
    let origin = post(&app, &initialize())
        .header("origin", "https://strategyspace.example.com")
        .send()
        .await
        .unwrap();
    assert_eq!(origin.status(), 403);
    let get = reqwest::Client::new()
        .get(app.url("/api/mcp"))
        .header("cf-access-jwt-assertion", service_jwt(&app, CLIENT_ID))
        .header("accept", "text/event-stream")
        .send()
        .await
        .unwrap();
    assert_eq!(get.status(), 405);
    let huge = json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call",
        "params": {"name": "market_status", "arguments": {"pad": "x".repeat(1_100_000)}}});
    let large = post(&app, &huge).send().await.unwrap();
    assert_eq!(large.status(), 413);
    let started = Instant::now();
    let listen = reqwest::Client::new()
        .post(app.url("/api/mcp"))
        .header("cf-access-jwt-assertion", service_jwt(&app, CLIENT_ID))
        .header("content-type", "application/json")
        .header("accept", "application/json, text/event-stream")
        .header("mcp-protocol-version", "2026-07-28")
        .header("mcp-method", "subscriptions/listen")
        .json(
            &json!({"jsonrpc": "2.0", "id": 3, "method": "subscriptions/listen",
            "params": {"notifications": {"toolsListChanged": true}, "_meta": {
                "io.modelcontextprotocol/protocolVersion": "2026-07-28",
                "io.modelcontextprotocol/clientInfo": {"name": "test", "version": "1"},
                "io.modelcontextprotocol/clientCapabilities": {}}}}),
        )
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .unwrap();
    let body = listen.text().await.unwrap();
    assert!(started.elapsed() < Duration::from_secs(5));
    assert!(body.contains("-32601"), "{body}");
    app.stop().await;
}

#[tokio::test]
async fn the_app_stops_in_its_usual_time_while_a_client_is_connected() {
    let app = TestApp::start().await;
    connected(&app).await;
    let client = crate::mcp::client(&app, ClientLifecycleMode::Initialize).await;
    let started = Instant::now();
    app.stop().await;
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "{:?}",
        started.elapsed()
    );
    drop(client);
}
