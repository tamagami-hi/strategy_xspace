use crate::app::{ACCESS_EMAIL, Auth, TestApp};
use crate::keys::{AUDIENCE, FEED_AUDIENCE, other_pair, sign, team_pair};
use crate::mcp::{
    CLIENT_ID, MCP_AUDIENCE, enable, reader, register, revoke, service_claims, service_token,
    user_id,
};
use crate::route_table::routes;
use axum::body::{Body, to_bytes};
use axum::extract::Extension;
use axum::http::{Request, StatusCode};
use axum::routing::post;
use axum::{Json, Router, middleware};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::auth::gate::AccessGate;
use ssp_app::auth::mcp::{McpCaller, McpGate, require_mcp_client};
use ssp_app::clock::Clock;
use ssp_app::config::{AccessMode, AccessSettings};
use ssp_app::http::AppState;
use std::sync::Arc;
use tower::ServiceExt;

async fn stand_in(Extension(caller): Extension<McpCaller>, request: Request<Body>) -> Json<Value> {
    let headers: Vec<&str> = request.headers().keys().map(|name| name.as_str()).collect();
    Json(json!({
        "client": caller.client.name,
        "user": caller.signed.user.username,
        "role": caller.signed.user.role,
        "access_email": caller.signed.access_email,
        "headers": headers,
    }))
}

fn jwt_gate(app: &TestApp) -> McpGate {
    let settings = AccessSettings {
        team_domain: app.jwks.team_domain.clone(),
        audience: MCP_AUDIENCE.to_string(),
    };
    McpGate::from_config(&AccessMode::Required(None), Some(&settings)).unwrap()
}

pub fn state_of(app: &TestApp, gate: McpGate) -> AppState {
    AppState {
        configured: true,
        db: Some(app.pool.clone()),
        gate: Arc::new(AccessGate::Closed),
        mcp_gate: Arc::new(gate),
        clock: app.clock.clone(),
        session_days: 7,
        catalogues: Arc::default(),
        sources: None,
        app_data: None,
        lot_refresh_configured: false,
        span_dir: None,
        rates_dir: None,
        candles_dir: None,
        cache_dir: None,
        replays: Arc::default(),
        limits: Arc::default(),
        stock_lists: Arc::default(),
        chain_expiries: Arc::default(),
        lot_rises: Arc::default(),
        undated_rates: Arc::default(),
        what_if: ssp_app::replay::whatif::installed::WhatIf::absent(),
        boards: Arc::default(),
        live: Arc::new(ssp_app::live::desk::Live::of(
            &ssp_app::live::settings::LiveSetup::from_lookup(|_| None),
            None,
        )),
    }
}

fn guarded(app: &TestApp, gate: McpGate) -> Router {
    let state = state_of(app, gate);
    Router::new()
        .route("/api/mcp", post(stand_in))
        .layer(middleware::from_fn_with_state(
            state.clone(),
            require_mcp_client,
        ))
        .with_state(state)
}

async fn call(router: &Router, headers: &[(&str, String)]) -> (StatusCode, Value) {
    let mut request = Request::post("/api/mcp");
    for (name, value) in headers {
        request = request.header(*name, value);
    }
    let response = router
        .clone()
        .oneshot(request.body(Body::empty()).unwrap())
        .await
        .unwrap();
    let status = response.status();
    let bytes = to_bytes(response.into_body(), usize::MAX).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

fn now(app: &TestApp) -> i64 {
    app.clock.now().unix_timestamp()
}

fn jwt(token: String) -> (&'static str, String) {
    ("cf-access-jwt-assertion", token)
}

#[tokio::test]
async fn a_registered_service_token_passes_as_its_user_and_every_other_jwt_is_refused() {
    let app = TestApp::start().await;
    let (_, owner) = reader(&app, "reader").await;
    register(&app.pool, owner, "Laptop", CLIENT_ID).await;
    enable(&app.pool, true).await;
    let router = guarded(&app, jwt_gate(&app));
    let token = service_token(&app.jwks, CLIENT_ID, now(&app));
    let (status, body) = call(
        &router,
        &[
            jwt(token),
            ("authorization", "Bearer something".to_string()),
            ("cf-access-client-id", CLIENT_ID.to_string()),
            ("cf-access-client-secret", "the secret".to_string()),
        ],
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["client"], "Laptop");
    assert_eq!(body["user"], "reader");
    assert_eq!(body["access_email"], "mcp:Laptop");
    let headers: Vec<&str> = body["headers"]
        .as_array()
        .unwrap()
        .iter()
        .map(|name| name.as_str().unwrap())
        .collect();
    for gone in [
        "authorization",
        "cf-access-client-id",
        "cf-access-client-secret",
    ] {
        assert!(!headers.contains(&gone), "{gone} reached the handler");
    }
    let used: Option<time::OffsetDateTime> =
        sqlx::query_scalar("select last_used_at from mcp_clients where client_id = $1")
            .bind(CLIENT_ID)
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(used.is_some());
    let at = now(&app);
    let mut wrong_audience = service_claims(&app.jwks, CLIENT_ID, at);
    wrong_audience["aud"] = json!([AUDIENCE]);
    let mut feed = service_claims(&app.jwks, CLIENT_ID, at);
    feed["aud"] = json!([FEED_AUDIENCE]);
    let mut expired = service_claims(&app.jwks, CLIENT_ID, at);
    expired["exp"] = json!(at - 3600);
    let mut nameless = service_claims(&app.jwks, CLIENT_ID, at);
    nameless.as_object_mut().unwrap().remove("common_name");
    let mut person = app.jwks.claims(ACCESS_EMAIL, at);
    person["aud"] = json!([MCP_AUDIENCE]);
    let refused = [
        ("missing", Vec::new()),
        (
            "wrong signature",
            vec![jwt(sign(
                "team-key-1",
                other_pair(),
                &service_claims(&app.jwks, CLIENT_ID, at),
            ))],
        ),
        (
            "wrong audience",
            vec![jwt(sign("team-key-1", team_pair(), &wrong_audience))],
        ),
        ("feed", vec![jwt(sign("team-key-1", team_pair(), &feed))]),
        (
            "expired",
            vec![jwt(sign("team-key-1", team_pair(), &expired))],
        ),
        (
            "no common_name",
            vec![jwt(sign("team-key-1", team_pair(), &nameless))],
        ),
        (
            "a person's",
            vec![jwt(sign("team-key-1", team_pair(), &person))],
        ),
        ("the dashboard's", vec![jwt(app.token(ACCESS_EMAIL))]),
        (
            "the client header alone",
            vec![("cf-access-client-id", CLIENT_ID.to_string())],
        ),
    ];
    for (case, headers) in refused {
        let (status, body) = call(&router, &headers).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED, "{case}: {body}");
        assert_eq!(body["error"]["code"], "access_required", "{case}");
        let message = body["error"]["message"].as_str().unwrap();
        assert!(message.contains("service token"), "{case}: {body}");
    }
    app.stop().await;
}

#[tokio::test]
async fn off_unknown_revoked_and_a_disabled_user_each_have_their_code() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let (_, owner) = reader(&app, "reader").await;
    let row = register(&app.pool, owner, "Laptop", CLIENT_ID).await;
    let router = guarded(&app, jwt_gate(&app));
    let token = |client: &str| vec![jwt(service_token(&app.jwks, client, now(&app)))];
    let (status, body) = call(&router, &token(CLIENT_ID)).await;
    assert_eq!(
        (status, &body["error"]["code"]),
        (StatusCode::FORBIDDEN, &json!("mcp_off"))
    );
    enable(&app.pool, true).await;
    let (status, body) = call(&router, &token("someone-else.access")).await;
    assert_eq!(
        (status, &body["error"]["code"]),
        (StatusCode::FORBIDDEN, &json!("mcp_unknown_client"))
    );
    let disabled = app
        .call(
            Method::PATCH,
            &format!("/api/v1/admin/users/{owner}"),
            &admin,
            Some(json!({"active": false})),
        )
        .await;
    assert_eq!(disabled.status, 200, "{}", disabled.text);
    let (_, body) = call(&router, &token(CLIENT_ID)).await;
    assert_eq!(body["error"]["code"], "account_disabled");
    revoke(&app.pool, row).await;
    let (status, body) = call(&router, &token(CLIENT_ID)).await;
    assert_eq!(
        (status, &body["error"]["code"]),
        (StatusCode::FORBIDDEN, &json!("mcp_unknown_client"))
    );
    app.stop().await;
}

#[tokio::test]
async fn the_admins_connection_acts_as_a_plain_user() {
    let app = TestApp::start().await;
    let admin_id = user_id(&app.pool, "admin").await;
    register(&app.pool, admin_id, "Desk", CLIENT_ID).await;
    enable(&app.pool, true).await;
    let router = guarded(&app, jwt_gate(&app));
    let (status, body) = call(
        &router,
        &[jwt(service_token(&app.jwks, CLIENT_ID, now(&app)))],
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["user"], "admin");
    assert_eq!(body["role"], "user");
    app.stop().await;
}

#[tokio::test]
async fn with_access_off_the_header_names_the_client_and_with_it_on_the_header_is_ignored() {
    let app = TestApp::start().await;
    let (auth, owner) = reader(&app, "reader").await;
    register(&app.pool, owner, "Laptop", CLIENT_ID).await;
    enable(&app.pool, true).await;
    let header = [("cf-access-client-id", CLIENT_ID.to_string())];
    let (status, body) = call(&guarded(&app, McpGate::Development), &header).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["client"], "Laptop");
    let (status, _) = call(&guarded(&app, jwt_gate(&app)), &header).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let (status, _) = call(&guarded(&app, McpGate::Closed), &header).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    let cookie = [
        jwt(app.token(ACCESS_EMAIL)),
        (
            "cookie",
            format!("ssp_session={}", auth.cookie.clone().unwrap()),
        ),
    ];
    let (status, _) = call(&guarded(&app, jwt_gate(&app)), &cookie).await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
    app.stop().await;
}

#[tokio::test]
async fn a_service_token_opens_no_route_of_the_dashboard() {
    let app = TestApp::start().await;
    let (auth, owner) = reader(&app, "reader").await;
    register(&app.pool, owner, "Laptop", CLIENT_ID).await;
    enable(&app.pool, true).await;
    let token = service_token(&app.jwks, CLIENT_ID, now(&app));
    for (verb, path) in routes() {
        let reply = app
            .http_with_jwt(
                Method::from_bytes(verb.as_bytes()).unwrap(),
                &path,
                &token,
                &Auth {
                    email: None,
                    ..auth.clone()
                },
            )
            .await;
        assert_eq!(reply.status, 401, "{verb} {path}: {}", reply.text);
    }
    app.stop().await;
}
