use crate::app::{ACCESS_EMAIL, ADMIN_PASSWORD, ADMIN_USERNAME, Auth, Reply, TestApp};
use reqwest::Method;
use serde_json::json;
use ssp_app::auth::token::sha256;
use time::Duration;

async fn me(app: &TestApp, auth: &Auth) -> Reply {
    app.call(Method::GET, "/api/v1/auth/me", auth, None).await
}

fn code(reply: &Reply) -> (u16, Option<&str>) {
    (reply.status, reply.body["error"]["code"].as_str())
}

#[tokio::test]
async fn only_the_hash_of_the_session_id_is_stored() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let cookie = admin.cookie.clone().unwrap();
    let rows: Vec<(Vec<u8>, String, String)> =
        sqlx::query_as("select id_hash, csrf_token, access_email from sessions")
            .fetch_all(&app.pool)
            .await
            .unwrap();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].0, sha256(&cookie));
    assert_eq!(rows[0].0.len(), 32);
    assert_eq!(Some(rows[0].1.clone()), admin.csrf);
    assert_eq!(rows[0].2, ACCESS_EMAIL);
    let leaked: i64 = sqlx::query_scalar(
        "select count(*) from sessions where position($1 in csrf_token || access_email \
         || coalesce(user_agent, '') || encode(id_hash, 'escape')) > 0",
    )
    .bind(&cookie)
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(leaked, 0);
    app.stop().await;
}

#[tokio::test]
async fn me_answers_the_user_the_csrf_token_and_when_the_session_ends() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let reply = me(&app, &admin).await;
    assert_eq!(reply.status, 200);
    assert_eq!(reply.body["user"]["username"], ADMIN_USERNAME);
    assert_eq!(reply.body["csrf_token"].as_str(), admin.csrf.as_deref());
    assert_eq!(reply.body["access_email"], ACCESS_EMAIL);
    let ends = app.clock.now_at(Duration::days(7));
    assert_eq!(
        reply.body["session_expires_ts"].as_i64(),
        Some(ends.unix_timestamp() * 1000)
    );
    app.stop().await;
}

#[tokio::test]
async fn a_session_ends_seven_days_after_it_began() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    app.clock.advance(Duration::days(7) - Duration::seconds(1));
    assert_eq!(me(&app, &admin).await.status, 200);
    app.clock.advance(Duration::seconds(1));
    assert_eq!(
        code(&me(&app, &admin).await),
        (401, Some("session_expired"))
    );
    app.stop().await;
}

#[tokio::test]
async fn a_session_goes_on_through_another_access_email() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let elsewhere = admin.as_email("someone.else@example.com");
    let through_elsewhere = me(&app, &elsewhere).await;
    assert_eq!(through_elsewhere.status, 200, "{}", through_elsewhere.text);
    assert_eq!(through_elsewhere.body["user"]["username"], ADMIN_USERNAME);
    assert_eq!(
        through_elsewhere.body["access_email"],
        "someone.else@example.com"
    );
    assert_eq!(me(&app, &admin).await.status, 200);
    let revoked: i64 =
        sqlx::query_scalar("select count(*) from sessions where revoked_at is not null")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(revoked, 0);
    app.stop().await;
}

#[tokio::test]
async fn a_state_changing_request_needs_this_sessions_csrf_token() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let other = app.admin().await;
    let logout = |auth: Auth| {
        let app = &app;
        async move {
            app.call(Method::POST, "/api/v1/auth/logout", &auth, None)
                .await
        }
    };
    assert_eq!(
        code(&logout(admin.without_csrf()).await),
        (403, Some("csrf"))
    );
    let crossed = Auth {
        csrf: other.csrf.clone(),
        ..admin.clone()
    };
    assert_eq!(code(&logout(crossed).await), (403, Some("csrf")));
    let create = app
        .call(
            Method::POST,
            "/api/v1/admin/users",
            &admin.without_csrf(),
            Some(json!({})),
        )
        .await;
    assert_eq!(code(&create), (403, Some("csrf")));
    assert_eq!(me(&app, &admin.without_csrf()).await.status, 200);
    assert_eq!(logout(admin.clone()).await.status, 204);
    app.stop().await;
}

#[tokio::test]
async fn a_first_password_blocks_every_route_but_me_change_password_and_logout() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let (_, one_time) = app.create_user(&admin, "newcomer").await;
    let first = app
        .login("newcomer", &one_time, "newcomer@example.com")
        .await;
    let users = app
        .call(Method::GET, "/api/v1/admin/users", &first, None)
        .await;
    assert_eq!(code(&users), (403, Some("password_change_required")));
    let reply = me(&app, &first).await;
    assert_eq!(reply.status, 200);
    assert_eq!(reply.body["user"]["must_change_password"], true);
    let weak = json!({"current_password": one_time, "new_password": "short"});
    let refused = app
        .call(
            Method::POST,
            "/api/v1/auth/change-password",
            &first,
            Some(weak),
        )
        .await;
    assert_eq!(code(&refused), (400, Some("validation_failed")));
    assert_eq!(refused.body["error"]["details"][0]["path"], "new_password");
    let change = json!({"current_password": one_time, "new_password": "newcomer's own password"});
    let changed = app
        .call(
            Method::POST,
            "/api/v1/auth/change-password",
            &first,
            Some(change),
        )
        .await;
    assert_eq!(changed.status, 204, "{}", changed.text);
    assert_eq!(
        me(&app, &first).await.body["user"]["must_change_password"],
        false
    );
    let users = app
        .call(Method::GET, "/api/v1/admin/users", &first, None)
        .await;
    assert_eq!(code(&users), (403, Some("forbidden")));
    app.stop().await;
}

#[tokio::test]
async fn a_password_change_revokes_the_users_other_sessions() {
    let app = TestApp::start().await;
    let this = app.admin().await;
    let other = app.admin().await;
    let wrong =
        json!({"current_password": "not the password", "new_password": "a brand new password"});
    let refused = app
        .call(
            Method::POST,
            "/api/v1/auth/change-password",
            &this,
            Some(wrong),
        )
        .await;
    assert_eq!(code(&refused), (400, Some("validation_failed")));
    assert_eq!(
        refused.body["error"]["details"][0]["path"],
        "current_password"
    );
    let change =
        json!({"current_password": ADMIN_PASSWORD, "new_password": "a brand new password"});
    let changed = app
        .call(
            Method::POST,
            "/api/v1/auth/change-password",
            &this,
            Some(change),
        )
        .await;
    assert_eq!(changed.status, 204);
    assert_eq!(me(&app, &this).await.status, 200);
    assert_eq!(
        code(&me(&app, &other).await),
        (401, Some("session_expired"))
    );
    let old = json!({"username": ADMIN_USERNAME, "password": ADMIN_PASSWORD});
    let login = app
        .call(
            Method::POST,
            "/api/v1/auth/login",
            &Auth::email(ACCESS_EMAIL),
            Some(old),
        )
        .await;
    assert_eq!(login.status, 401);
    app.login(ADMIN_USERNAME, "a brand new password", ACCESS_EMAIL)
        .await;
    app.stop().await;
}

#[tokio::test]
async fn logout_revokes_the_session_and_clears_the_cookie() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let reply = app
        .call(Method::POST, "/api/v1/auth/logout", &admin, None)
        .await;
    assert_eq!(reply.status, 204);
    assert_eq!(
        reply.headers.get("set-cookie").unwrap(),
        "ssp_session=; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age=0"
    );
    assert_eq!(
        code(&me(&app, &admin).await),
        (401, Some("session_expired"))
    );
    app.stop().await;
}

#[tokio::test]
async fn a_disabled_account_is_refused_on_its_next_request() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let user = app.user(&admin, "leaving").await;
    sqlx::query("update users set active = false where username = 'leaving'")
        .execute(&app.pool)
        .await
        .unwrap();
    assert_eq!(
        code(&me(&app, &user).await),
        (401, Some("account_disabled"))
    );
    app.stop().await;
}
