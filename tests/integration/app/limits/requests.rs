use super::*;
use crate::app::{ADMIN_EMAIL, ADMIN_PASSWORD, ADMIN_USERNAME};

#[tokio::test]
async fn a_session_has_exactly_forty_requests_and_refills_one_every_fifty_milliseconds() {
    let app = TestApp::start().await;
    let auth = app.admin().await;
    exhaust(&app, &auth).await;
    app.clock.advance(Duration::nanoseconds(49_999_999));
    limited(&request(&app, &auth).await);
    app.clock.advance(Duration::nanoseconds(1));
    assert_eq!(request(&app, &auth).await.status, 200);
    limited(&request(&app, &auth).await);
    app.clock.advance(Duration::seconds(1));
    for _ in 0..20 {
        assert_eq!(request(&app, &auth).await.status, 200);
    }
    limited(&request(&app, &auth).await);
    app.clock.advance(Duration::seconds(3));
    exhaust(&app, &auth).await;
    app.stop().await;
}

#[tokio::test]
async fn session_buckets_are_independent_and_only_the_injected_clock_earns_requests() {
    let app = TestApp::start().await;
    let first = app.admin().await;
    let second = app.admin().await;
    exhaust(&app, &first).await;
    exhaust(&app, &second).await;
    app.clock.advance(Duration::seconds(-1));
    limited(&request(&app, &first).await);
    app.clock.advance(Duration::seconds(1));
    limited(&request(&app, &first).await);
    app.clock.advance(Duration::milliseconds(50));
    assert_eq!(request(&app, &first).await.status, 200);
    assert_eq!(request(&app, &second).await.status, 200);
    app.stop().await;
}

#[tokio::test]
async fn concurrent_requests_cannot_spend_more_than_the_session_burst() {
    let app = TestApp::start().await;
    let auth = app.admin().await;
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..50 {
        let request = reqwest::Client::new()
            .get(app.url("/api/v1/auth/identity"))
            .header("cf-access-jwt-assertion", app.token(ADMIN_EMAIL))
            .header(
                "cookie",
                format!("ssp_session={}", auth.cookie.as_ref().unwrap()),
            );
        tasks.spawn(async move { request.send().await.unwrap().status().as_u16() });
    }
    let mut counts = (0, 0);
    while let Some(result) = tasks.join_next().await {
        match result.unwrap() {
            200 => counts.0 += 1,
            429 => counts.1 += 1,
            status => panic!("unexpected status {status}"),
        }
    }
    assert_eq!(counts, (40, 10));
    app.stop().await;
}

#[tokio::test]
async fn exhausted_buckets_do_not_replace_access_session_csrf_or_login_checks() {
    let app = TestApp::start().await;
    let auth = app.admin().await;
    exhaust(&app, &auth).await;
    let missing_access = Auth {
        email: None,
        ..auth.clone()
    };
    let reply = app
        .call(Method::GET, "/api/v1/auth/me", &missing_access, None)
        .await;
    assert_eq!(
        (reply.status, reply.body["error"]["code"].as_str()),
        (401, Some("access_required"))
    );
    let reply = app
        .call(
            Method::POST,
            "/api/v1/auth/logout",
            &auth.without_csrf(),
            None,
        )
        .await;
    assert_eq!(
        (reply.status, reply.body["error"]["code"].as_str()),
        (403, Some("csrf"))
    );
    let reply = app
        .call(
            Method::GET,
            "/api/v1/auth/me",
            &Auth::email(ADMIN_EMAIL),
            None,
        )
        .await;
    assert_eq!(
        (reply.status, reply.body["error"]["code"].as_str()),
        (401, Some("session_expired"))
    );
    for _ in 0..5 {
        let reply = app
            .call(
                Method::POST,
                "/api/v1/auth/login",
                &Auth::email(ADMIN_EMAIL),
                Some(json!({"username": ADMIN_USERNAME, "password": "incorrect password"})),
            )
            .await;
        assert_eq!(
            (reply.status, reply.body["error"]["code"].as_str()),
            (401, Some("invalid_credentials"))
        );
    }
    let reply = app
        .call(
            Method::POST,
            "/api/v1/auth/login",
            &Auth::email(ADMIN_EMAIL),
            Some(json!({"username": ADMIN_USERNAME, "password": ADMIN_PASSWORD})),
        )
        .await;
    assert_eq!(
        (reply.status, reply.body["error"]["code"].as_str()),
        (401, Some("invalid_credentials"))
    );
    let mismatch = auth.as_email("someone.else@example.com");
    let reply = app
        .call(Method::GET, "/api/v1/auth/me", &mismatch, None)
        .await;
    assert_eq!(
        (reply.status, reply.body["error"]["code"].as_str()),
        (401, Some("identity_mismatch"))
    );
    let reply = app.call(Method::GET, "/api/v1/auth/me", &auth, None).await;
    assert_eq!(
        (reply.status, reply.body["error"]["code"].as_str()),
        (401, Some("session_expired"))
    );
    app.stop().await;
}

#[tokio::test]
async fn authenticated_api_errors_and_dashboard_requests_share_the_same_bucket() {
    let app = TestApp::start().await;
    let auth = app.admin().await;
    for _ in 0..20 {
        assert_eq!(
            app.call(Method::GET, "/api/v1/absent", &auth, None)
                .await
                .status,
            404
        );
        assert_eq!(app.call(Method::GET, "/", &auth, None).await.status, 404);
    }
    limited(&request(&app, &auth).await);
    assert_eq!(
        app.call(Method::GET, "/health", &Auth::default(), None)
            .await
            .status,
        200
    );
    app.stop().await;
}
