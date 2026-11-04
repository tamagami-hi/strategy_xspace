use crate::app::{ADMIN_EMAIL, ADMIN_USERNAME, Auth, Reply, TestApp};
use reqwest::Method;
use serde_json::{Value, json};
use uuid::Uuid;

fn code(reply: &Reply) -> (u16, Option<&str>) {
    (reply.status, reply.body["error"]["code"].as_str())
}

async fn id_of(app: &TestApp, username: &str) -> Uuid {
    sqlx::query_scalar("select id from users where username = $1")
        .bind(username)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

async fn live_sessions(app: &TestApp, user: Uuid) -> i64 {
    sqlx::query_scalar("select count(*) from sessions where user_id = $1 and revoked_at is null")
        .bind(user)
        .fetch_one(&app.pool)
        .await
        .unwrap()
}

async fn audited(app: &TestApp, action: &str) -> Vec<(String, String, Option<Value>)> {
    sqlx::query_as(
        "select actor_username, target_id, detail from audit_events where action = $1 order by id",
    )
    .bind(action)
    .fetch_all(&app.pool)
    .await
    .unwrap()
}

async fn patch(app: &TestApp, admin: &Auth, user: Uuid, body: Value) -> Reply {
    let path = format!("/api/v1/admin/users/{user}");
    app.call(Method::PATCH, &path, admin, Some(body)).await
}

async fn reset(app: &TestApp, admin: &Auth, user: Uuid) -> Reply {
    let path = format!("/api/v1/admin/users/{user}/reset-password");
    app.call(Method::POST, &path, admin, None).await
}

async fn login_as(app: &TestApp, username: &str, password: &str, email: &str) -> Reply {
    let body = json!({"username": username, "password": password});
    let auth = Auth::email(email);
    app.call(Method::POST, "/api/v1/auth/login", &auth, Some(body))
        .await
}

async fn me(app: &TestApp, auth: &Auth) -> Reply {
    app.call(Method::GET, "/api/v1/auth/me", auth, None).await
}

#[tokio::test]
async fn a_disabled_account_loses_every_session_at_once_and_an_enabled_one_signs_in_again() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let first = app.user(&admin, "leaving").await;
    let password = "leaving's own password";
    let second = app.login("leaving", password, "leaving@example.com").await;
    let user = id_of(&app, "leaving").await;
    assert_eq!(live_sessions(&app, user).await, 2);
    let disabled = patch(&app, &admin, user, json!({"active": false})).await;
    assert_eq!(disabled.status, 200, "{}", disabled.text);
    assert_eq!(disabled.body["id"], user.to_string());
    assert_eq!(disabled.body["active"], false);
    assert_eq!(live_sessions(&app, user).await, 0);
    for session in [&first, &second] {
        assert_eq!(
            code(&me(&app, session).await),
            (401, Some("account_disabled"))
        );
    }
    let refused = login_as(&app, "leaving", password, "leaving@example.com").await;
    assert_eq!(code(&refused), (401, Some("invalid_credentials")));
    let enabled = patch(&app, &admin, user, json!({"active": true})).await;
    assert_eq!(enabled.status, 200, "{}", enabled.text);
    assert_eq!(enabled.body["active"], true);
    app.login("leaving", password, "leaving@example.com").await;
    let user_text = user.to_string();
    for action in ["user_disabled", "user_enabled"] {
        let events = audited(&app, action).await;
        assert_eq!(events.len(), 1, "{action}");
        assert_eq!(
            (events[0].0.as_str(), events[0].1.as_str()),
            (ADMIN_USERNAME, user_text.as_str())
        );
    }
    app.stop().await;
}

#[tokio::test]
async fn a_rebound_email_revokes_the_sessions_and_only_the_new_email_signs_in() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let session = app.user(&admin, "mover").await;
    let user = id_of(&app, "mover").await;
    let password = "mover's own password";
    let moved = patch(&app, &admin, user, json!({"email": " Moved@Example.com "})).await;
    assert_eq!(moved.status, 200, "{}", moved.text);
    assert_eq!(moved.body["email"], "moved@example.com");
    assert_eq!(moved.body["active"], true);
    assert_eq!(live_sessions(&app, user).await, 0);
    assert_eq!(
        code(&me(&app, &session).await),
        (401, Some("session_expired"))
    );
    let old = login_as(&app, "mover", password, "mover@example.com").await;
    assert_eq!(code(&old), (401, Some("invalid_credentials")));
    app.login("mover", password, "moved@example.com").await;
    let events = audited(&app, "user_email_changed").await;
    assert_eq!(events.len(), 1);
    assert_eq!(
        events[0].2,
        Some(json!({"email": "moved@example.com", "was": "mover@example.com"}))
    );
    let again = patch(&app, &admin, user, json!({"email": "moved@example.com"})).await;
    assert_eq!(again.status, 200, "{}", again.text);
    assert_eq!(audited(&app, "user_email_changed").await.len(), 1);
    app.stop().await;
}

#[tokio::test]
async fn a_reset_password_is_shown_once_revokes_the_sessions_and_must_be_changed() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let session = app.user(&admin, "forgetful").await;
    let user = id_of(&app, "forgetful").await;
    let reply = reset(&app, &admin, user).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert_eq!(reply.body["user"]["id"], user.to_string());
    assert_eq!(reply.body["user"]["must_change_password"], true);
    let one_time = reply.body["one_time_password"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(one_time.len(), 24);
    assert_eq!(live_sessions(&app, user).await, 0);
    assert_eq!(
        code(&me(&app, &session).await),
        (401, Some("session_expired"))
    );
    let old = login_as(
        &app,
        "forgetful",
        "forgetful's own password",
        "forgetful@example.com",
    )
    .await;
    assert_eq!(code(&old), (401, Some("invalid_credentials")));
    let fresh = app
        .login("forgetful", &one_time, "forgetful@example.com")
        .await;
    assert_eq!(
        me(&app, &fresh).await.body["user"]["must_change_password"],
        true
    );
    let strategies = app
        .call(Method::GET, "/api/v1/strategies", &fresh, None)
        .await;
    assert_eq!(code(&strategies), (403, Some("password_change_required")));
    let events = audited(&app, "user_password_reset").await;
    assert_eq!(events.len(), 1);
    assert_eq!(events[0].1, user.to_string());
    let rows: String =
        sqlx::query_scalar("select coalesce(string_agg(detail::text, ''), '') from audit_events")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(!rows.contains(&one_time));
    app.stop().await;
}

#[tokio::test]
async fn a_personal_quota_is_set_kept_cleared_and_audited_once_per_change() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    app.create_user(&admin, "bob", "bob@example.com").await;
    let bob = id_of(&app, "bob").await;
    let set = patch(&app, &admin, bob, json!({"storage_quota_bytes": 5_000})).await;
    assert_eq!(set.status, 200, "{}", set.text);
    assert_eq!(set.body["storage_quota_bytes"], 5_000);
    let kept = patch(&app, &admin, bob, json!({"active": true})).await;
    assert_eq!(kept.body["storage_quota_bytes"], 5_000);
    let same = patch(&app, &admin, bob, json!({"storage_quota_bytes": 5_000})).await;
    assert_eq!(same.status, 200, "{}", same.text);
    let cleared = patch(&app, &admin, bob, json!({"storage_quota_bytes": null})).await;
    assert_eq!(cleared.status, 200, "{}", cleared.text);
    assert!(cleared.body["storage_quota_bytes"].is_null());
    let listed = app
        .call(Method::GET, "/api/v1/admin/users", &admin, None)
        .await;
    let row = listed.body["items"].as_array().unwrap();
    let row = row.iter().find(|row| row["username"] == "bob").unwrap();
    assert!(row["storage_quota_bytes"].is_null());
    let id = bob.to_string();
    assert_eq!(
        audited(&app, "user_quota_changed").await,
        [
            (
                ADMIN_USERNAME.to_string(),
                id.clone(),
                Some(json!({"storage_quota_bytes": 5_000, "was": null})),
            ),
            (
                ADMIN_USERNAME.to_string(),
                id,
                Some(json!({"storage_quota_bytes": null, "was": 5_000})),
            ),
        ]
    );
    app.stop().await;
}

#[tokio::test]
async fn a_quota_that_is_no_whole_byte_count_is_refused_and_changes_nothing() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    app.create_user(&admin, "bob", "bob@example.com").await;
    let bob = id_of(&app, "bob").await;
    for bad in [json!(-1), json!(1.5), json!("1"), json!(u64::MAX)] {
        let body = json!({"storage_quota_bytes": bad});
        let refused = patch(&app, &admin, bob, body).await;
        assert_eq!(code(&refused), (400, Some("validation_failed")), "{bad}");
        assert_eq!(
            refused.body["error"]["details"][0]["path"],
            "storage_quota_bytes"
        );
    }
    assert!(audited(&app, "user_quota_changed").await.is_empty());
    app.stop().await;
}

#[tokio::test]
async fn the_admins_own_account_changes_only_on_the_console() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let me_id = id_of(&app, ADMIN_USERNAME).await;
    for body in [
        json!({"active": false}),
        json!({"email": "elsewhere@example.com"}),
    ] {
        let reply = patch(&app, &admin, me_id, body).await;
        assert_eq!(code(&reply), (409, Some("conflict")), "{}", reply.text);
    }
    assert_eq!(
        code(&reset(&app, &admin, me_id).await),
        (409, Some("conflict"))
    );
    let still = me(&app, &admin).await;
    assert_eq!(still.status, 200);
    assert_eq!(still.body["user"]["email"], ADMIN_EMAIL);
    app.stop().await;
}

#[tokio::test]
async fn a_change_is_refused_with_its_path_a_conflict_or_not_found() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    app.create_user(&admin, "taken", "taken@example.com").await;
    let (account, _) = app
        .create_user(&admin, "someone", "someone@example.com")
        .await;
    let user: Uuid = account["id"].as_str().unwrap().parse().unwrap();
    let empty = patch(&app, &admin, user, json!({})).await;
    assert_eq!(code(&empty), (400, Some("validation_failed")));
    let bad = patch(&app, &admin, user, json!({"email": "nowhere"})).await;
    assert_eq!(code(&bad), (400, Some("validation_failed")));
    assert_eq!(bad.body["error"]["details"][0]["path"], "email");
    let taken = patch(&app, &admin, user, json!({"email": "taken@example.com"})).await;
    assert_eq!(code(&taken), (409, Some("conflict")));
    let garbled = patch(&app, &admin, user, json!({"active": "no"})).await;
    assert_eq!(code(&garbled), (400, Some("bad_request")));
    let missing = Uuid::now_v7();
    assert_eq!(
        code(&patch(&app, &admin, missing, json!({"active": false})).await),
        (404, Some("not_found"))
    );
    assert_eq!(
        code(&reset(&app, &admin, missing).await),
        (404, Some("not_found"))
    );
    let malformed = app
        .call(
            Method::POST,
            "/api/v1/admin/users/not-an-id/reset-password",
            &admin,
            None,
        )
        .await;
    assert_eq!(code(&malformed), (404, Some("not_found")));
    let teammate = app.user(&admin, "teammate").await;
    let forbidden = patch(&app, &teammate, user, json!({"active": false})).await;
    assert_eq!(code(&forbidden), (403, Some("forbidden")));
    assert_eq!(
        code(&reset(&app, &teammate, user).await),
        (403, Some("forbidden"))
    );
    let after = sqlx::query_scalar::<_, bool>("select active from users where id = $1")
        .bind(user)
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert!(after);
    app.stop().await;
}
