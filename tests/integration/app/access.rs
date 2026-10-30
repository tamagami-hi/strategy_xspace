use crate::app::{ADMIN_EMAIL, Auth, TestApp};
use crate::keys::{FEED_AUDIENCE, jwk, other_pair, sign, team_pair};
use reqwest::Method;
use serde_json::json;
use time::Duration;

const RUN: &str = "01a18e00-0000-7000-8000-000000000000";
const GRANTEE: &str = "01a18e00-0000-7000-8000-000000000001";
const STRATEGY: &str = "01a18e00-0000-7000-8000-000000000002";

fn admin_routes() -> Vec<(&'static str, String)> {
    let (rates, holidays) = ("/api/v1/admin/risk-free-rates", "/api/v1/admin/holidays");
    let plans = "/api/v1/admin/brokerage-plans";
    vec![
        ("GET", rates.into()),
        ("POST", rates.into()),
        ("PATCH", format!("{rates}/1")),
        ("GET", holidays.into()),
        ("POST", holidays.into()),
        ("DELETE", format!("{holidays}/1")),
        ("GET", plans.into()),
        ("POST", plans.into()),
        ("PATCH", format!("{plans}/1")),
        ("POST", format!("{plans}/1/verify")),
    ]
}

fn strategy_routes() -> Vec<(&'static str, String)> {
    let strategy = format!("/api/v1/strategies/{STRATEGY}");
    vec![
        ("GET", "/api/v1/strategies".into()),
        ("POST", "/api/v1/strategies".into()),
        ("POST", "/api/v1/strategies/validate".into()),
        ("GET", "/api/v1/strategies/schema".into()),
        ("GET", strategy.clone()),
        ("PATCH", strategy.clone()),
        ("DELETE", strategy.clone()),
        ("POST", format!("{strategy}/versions")),
        ("GET", format!("{strategy}/versions/1")),
    ]
}

fn run_routes() -> Vec<(&'static str, String)> {
    let run = format!("/api/v1/runs/{RUN}");
    vec![
        ("GET", "/api/v1/runs".into()),
        ("POST", "/api/v1/runs".into()),
        ("GET", run.clone()),
        ("POST", format!("{run}/cancel")),
        ("GET", format!("{run}/metrics")),
        ("GET", format!("{run}/daily")),
        ("GET", format!("{run}/trades")),
        ("GET", format!("{run}/fills")),
        ("GET", format!("{run}/equity")),
        ("GET", format!("{run}/events")),
        ("GET", format!("{run}/adjustments")),
        ("POST", format!("{run}/adjustments")),
    ]
}

fn routes() -> Vec<(&'static str, String)> {
    let shares = format!("/api/v1/runs/{RUN}/shares");
    let mut routes = vec![
        ("GET", "/api/v1/auth/identity".into()),
        ("POST", "/api/v1/auth/login".into()),
        ("POST", "/api/v1/auth/logout".into()),
        ("GET", "/api/v1/auth/me".into()),
        ("POST", "/api/v1/auth/change-password".into()),
        ("GET", "/api/v1/admin/users".into()),
        ("POST", "/api/v1/admin/users".into()),
        ("GET", shares.clone()),
        ("POST", shares.clone()),
        ("DELETE", format!("{shares}/{GRANTEE}")),
        ("GET", "/api/v1/shared".into()),
        ("GET", "/api/v1/market/status".into()),
        ("GET", "/api/v1/market/underlyings".into()),
        ("GET", "/api/v1/jobs".into()),
        ("GET", "/api/v1/jobs/stream".into()),
    ];
    routes.extend(admin_routes());
    routes.extend(strategy_routes());
    routes.extend(run_routes());
    routes
}

fn behind_a_session(path: &str) -> bool {
    !path.ends_with("/login") && !path.ends_with("/identity")
}

fn method(name: &str) -> Method {
    Method::from_bytes(name.as_bytes()).unwrap()
}

#[tokio::test]
async fn every_route_and_the_dashboard_refuse_a_request_without_a_valid_access_jwt() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let without_jwt = Auth {
        email: None,
        ..admin.clone()
    };
    let pages = [("GET", "/".to_string()), ("GET", "/runs/1".to_string())];
    for (verb, path) in routes().into_iter().chain(pages) {
        let path = path.as_str();
        let reply = app
            .call(method(verb), path, &without_jwt, Some(json!({})))
            .await;
        assert_eq!(reply.status, 401, "{verb} {path}");
        assert_eq!(
            reply.body,
            json!({"error": {"code": "access_required", "message": ""}}),
            "{verb} {path}"
        );
        let forged = app
            .http_with_jwt(method(verb), path, "not.a.jwt", &admin)
            .await;
        assert_eq!(forged.status, 401, "{verb} {path} with a forged JWT");
    }
    let health = app
        .call(Method::GET, "/health", &Auth::default(), None)
        .await;
    assert_eq!(health.status, 200);
    app.stop().await;
}

#[tokio::test]
async fn every_route_but_login_and_identity_refuses_a_request_without_a_session() {
    let app = TestApp::start().await;
    let access_only = Auth::email(ADMIN_EMAIL);
    for (verb, path) in routes() {
        if !behind_a_session(&path) {
            continue;
        }
        let path = path.as_str();
        let reply = app
            .call(method(verb), path, &access_only, Some(json!({})))
            .await;
        assert_eq!(
            (reply.status, reply.body["error"]["code"].as_str()),
            (401, Some("session_expired")),
            "{verb} {path}"
        );
    }
    let identity = app
        .call(
            Method::GET,
            "/api/v1/auth/identity",
            &Auth::email("Ops@Example.com"),
            None,
        )
        .await;
    assert_eq!(identity.status, 200);
    assert_eq!(identity.body, json!({"access_email": "ops@example.com"}));
    app.stop().await;
}

#[tokio::test]
async fn a_token_for_the_feeds_audience_or_another_teams_key_is_refused() {
    let app = TestApp::start().await;
    let now = app.clock.now_unix();
    let mut feed = app.jwks.claims(ADMIN_EMAIL, now);
    feed["aud"] = json!([FEED_AUDIENCE]);
    let feed_token = sign("team-key-1", team_pair(), &feed);
    let forged = sign(
        "team-key-1",
        other_pair(),
        &app.jwks.claims(ADMIN_EMAIL, now),
    );
    for token in [feed_token, forged] {
        let reply = app
            .http_with_jwt(
                Method::GET,
                "/api/v1/auth/identity",
                &token,
                &Auth::default(),
            )
            .await;
        assert_eq!(reply.status, 401);
        assert_eq!(reply.body["error"]["code"], "access_required");
    }
    app.stop().await;
}

#[tokio::test]
async fn keys_are_fetched_for_an_unknown_kid_at_most_once_a_minute() {
    let app = TestApp::start().await;
    let identity = |token: String| {
        let app = &app;
        async move {
            let path = "/api/v1/auth/identity";
            let reply = app
                .http_with_jwt(Method::GET, path, &token, &Auth::default())
                .await;
            reply.status
        }
    };
    assert_eq!(identity(app.token(ADMIN_EMAIL)).await, 200);
    assert_eq!(app.jwks.hits(), 1);
    assert_eq!(identity(app.token(ADMIN_EMAIL)).await, 200);
    assert_eq!(app.jwks.hits(), 1);
    let claims = app.jwks.claims(ADMIN_EMAIL, app.clock.now_unix());
    let rotated = || sign("team-key-2", other_pair(), &claims);
    app.jwks
        .serve(json!({"keys": [jwk("team-key-1", team_pair()), jwk("team-key-2", other_pair())]}));
    assert_eq!(identity(rotated()).await, 401);
    assert_eq!(app.jwks.hits(), 1);
    app.clock.advance(Duration::seconds(59));
    assert_eq!(identity(rotated()).await, 401);
    assert_eq!(app.jwks.hits(), 1);
    app.clock.advance(Duration::seconds(1));
    let claims = app.jwks.claims(ADMIN_EMAIL, app.clock.now_unix());
    let fresh = sign("team-key-2", other_pair(), &claims);
    assert_eq!(identity(fresh).await, 200);
    assert_eq!(app.jwks.hits(), 2);
    app.stop().await;
}

#[tokio::test]
async fn every_route_behind_a_session_refuses_it_with_another_access_email() {
    let app = TestApp::start().await;
    for (verb, path) in routes() {
        if !behind_a_session(&path) {
            continue;
        }
        let session = app.admin().await;
        let elsewhere = session.as_email("someone.else@example.com");
        let reply = app
            .call(method(verb), &path, &elsewhere, Some(json!({})))
            .await;
        assert_eq!(
            (reply.status, reply.body["error"]["code"].as_str()),
            (401, Some("identity_mismatch")),
            "{verb} {path}"
        );
    }
    app.stop().await;
}
