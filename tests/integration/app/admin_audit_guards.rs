use super::*;

#[tokio::test]
async fn audit_requires_access_a_live_session_an_admin_and_a_changed_first_password() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let user = app.user(&admin, "teammate").await;
    let (_, password) = app
        .create_user(&admin, "first-login", "first@example.com")
        .await;
    let first = app
        .login("first-login", &password, "first@example.com")
        .await;
    let no_access = Auth {
        email: None,
        ..admin.clone()
    };
    for (auth, status, error) in [
        (no_access, 401, "access_required"),
        (Auth::email("admin@example.com"), 401, "session_expired"),
        (user.clone(), 403, "forbidden"),
        (first, 403, "password_change_required"),
    ] {
        let reply = get(&app, &auth, "").await;
        assert_eq!(code(&reply), (status, Some(error)), "{}", reply.text);
        assert!(
            reply.headers["content-type"]
                .to_str()
                .unwrap()
                .starts_with("application/json")
        );
    }
    sqlx::query("update users set active = false where username = 'teammate'")
        .execute(&app.pool)
        .await
        .unwrap();
    let disabled = get(&app, &user, "").await;
    assert_eq!(code(&disabled), (401, Some("account_disabled")));
    let mismatch = get(&app, &admin.as_email("teammate@example.com"), "").await;
    assert_eq!(code(&mismatch), (401, Some("identity_mismatch")));
    let revoked = get(&app, &admin, "").await;
    assert_eq!(code(&revoked), (401, Some("session_expired")));
    let admin = app.admin().await;
    let mut wrong_csrf = admin.clone();
    wrong_csrf.csrf = user.csrf;
    for auth in [&admin.without_csrf(), &wrong_csrf] {
        assert_eq!(get(&app, auth, "").await.status, 200, "GET needs no CSRF");
    }
    app.clock.advance(Duration::days(7));
    let expired = get(&app, &admin, "").await;
    assert_eq!(code(&expired), (401, Some("session_expired")));
    app.stop().await;
}

#[tokio::test]
async fn audit_rejects_bad_limits_foreign_or_invalid_id_cursors_and_empty_or_nul_filters() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let mut queries: Vec<String> = [
        "?limit=0",
        "?limit=501",
        "?limit=-1",
        "?limit=bad-number",
        "?cursor=",
        "?cursor=not-a-cursor",
        "?action=",
        "?actor=",
        "?actor=%20",
        "?action=%00",
        "?actor=%00",
    ]
    .into_iter()
    .map(str::to_string)
    .collect();
    for text in [
        "market_events:1",
        "audit_events:-1",
        "audit_events:0",
        "audit_events:+1",
        "audit_events:9223372036854775808",
        "audit_events:1.5",
        "audit_events:",
    ] {
        queries.push(format!("?cursor={}", URL_SAFE_NO_PAD.encode(text)));
    }
    for query in queries {
        let reply = get(&app, &admin, &query).await;
        assert_eq!(
            code(&reply),
            (400, Some("bad_request")),
            "{query}: {}",
            reply.text
        );
        assert!(reply.body["error"]["message"].is_string());
    }
    app.stop().await;
}

#[tokio::test]
async fn audit_database_failures_return_the_generic_internal_error_envelope() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    sqlx::query("alter table audit_events rename to unavailable_audit_events")
        .execute(&app.pool)
        .await
        .unwrap();
    let reply = get(&app, &admin, "").await;
    assert_eq!(code(&reply), (500, Some("internal")), "{}", reply.text);
    assert_eq!(reply.body["error"]["message"], "internal error");
    assert!(reply.body["error"]["request_id"].is_string());
    assert!(!reply.text.contains("unavailable_audit_events"));
    app.stop().await;
}
