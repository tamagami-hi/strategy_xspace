use crate::app::{
    ACCESS_EMAIL, ADMIN_PASSWORD, ADMIN_USERNAME, Auth, Reply, TestApp, session_cookie,
};
use reqwest::Method;
use serde_json::json;
use ssp_app::db::attempts;
use time::Duration;

async fn attempt(app: &TestApp, username: &str, password: &str, auth: &Auth) -> Reply {
    let body = json!({"username": username, "password": password});
    app.call(Method::POST, "/api/v1/auth/login", auth, Some(body))
        .await
}

type Audited = (String, Option<String>, Option<String>, Option<String>, bool);

fn from(address: &str, email: &str) -> Auth {
    Auth {
        address: Some(address.to_string()),
        ..Auth::email(email)
    }
}

async fn made_by_the_admin(app: &TestApp, admin: &Auth, username: &str) -> String {
    let body = json!({"username": username});
    let reply = app
        .call(Method::POST, "/api/v1/admin/users", admin, Some(body))
        .await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body["one_time_password"]
        .as_str()
        .unwrap()
        .to_string()
}

#[tokio::test]
async fn two_accounts_the_admin_made_sign_in_one_after_the_other_through_one_access_email() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let company = Auth::email(ACCESS_EMAIL);
    for username in ["ann", "bob"] {
        let one_time = made_by_the_admin(&app, &admin, username).await;
        let reply = attempt(&app, username, &one_time, &company).await;
        assert_eq!(reply.status, 200, "{username}: {}", reply.text);
        assert_eq!(reply.body["user"]["username"], username);
        let signed = Auth {
            cookie: session_cookie(&reply.headers),
            ..company.clone()
        };
        let me = app
            .call(Method::GET, "/api/v1/auth/me", &signed, None)
            .await;
        assert_eq!(me.status, 200, "{username}: {}", me.text);
        assert_eq!(me.body["user"]["username"], username);
        assert_eq!(me.body["access_email"], ACCESS_EMAIL);
    }
    app.stop().await;
}

#[tokio::test]
async fn the_admin_signs_in_through_whichever_access_email_comes_through() {
    let app = TestApp::start().await;
    let elsewhere = Auth::email("someone.else@example.com");
    let reply = attempt(&app, ADMIN_USERNAME, ADMIN_PASSWORD, &elsewhere).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let access: String = sqlx::query_scalar("select access_email from sessions")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(access, "someone.else@example.com");
    app.stop().await;
}

#[tokio::test]
async fn the_three_failure_causes_answer_byte_identical_responses() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let one_time = made_by_the_admin(&app, &admin, "disabled").await;
    sqlx::query("update users set active = false where username = 'disabled'")
        .execute(&app.pool)
        .await
        .unwrap();
    let access = Auth::email(ACCESS_EMAIL);
    let replies = [
        attempt(&app, "nobody", ADMIN_PASSWORD, &access).await,
        attempt(&app, ADMIN_USERNAME, "a wrong password!", &access).await,
        attempt(&app, "disabled", &one_time, &access).await,
    ];
    for reply in &replies {
        assert_eq!(reply.status, 401);
        assert_eq!(reply.text, replies[0].text);
        assert_eq!(
            reply.headers.get("content-type"),
            replies[0].headers.get("content-type")
        );
        assert!(session_cookie(&reply.headers).is_none());
    }
    assert_eq!(replies[0].body["error"]["code"], "invalid_credentials");
    let failures: i64 = sqlx::query_scalar("select count(*) from login_attempts where not success")
        .fetch_one(&app.pool)
        .await
        .unwrap();
    assert_eq!(failures, 3);
    app.stop().await;
}

#[tokio::test]
async fn a_login_sets_a_strict_secure_cookie_for_seven_days_and_answers_the_csrf_token() {
    let app = TestApp::start().await;
    let reply = attempt(&app, " Admin ", ADMIN_PASSWORD, &Auth::email(ACCESS_EMAIL)).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let set_cookie = reply.headers.get("set-cookie").unwrap().to_str().unwrap();
    let value = session_cookie(&reply.headers).unwrap();
    assert_eq!(
        set_cookie,
        format!("ssp_session={value}; HttpOnly; Secure; SameSite=Strict; Path=/; Max-Age=604800")
    );
    assert_eq!(value.len(), 43);
    let user = &reply.body["user"];
    assert_eq!(
        (user["username"].as_str(), user["role"].as_str()),
        (Some("admin"), Some("admin"))
    );
    assert_eq!(user.get("email"), None);
    assert_eq!(user["must_change_password"], false);
    assert_eq!(reply.body["csrf_token"].as_str().unwrap().len(), 43);
    app.stop().await;
}

#[tokio::test]
async fn five_failures_lock_a_username_for_fifteen_minutes() {
    let app = TestApp::start().await;
    let access = Auth::email(ACCESS_EMAIL);
    for _ in 0..4 {
        assert_eq!(
            attempt(&app, ADMIN_USERNAME, "wrong password!", &access)
                .await
                .status,
            401
        );
    }
    assert_eq!(
        attempt(&app, ADMIN_USERNAME, ADMIN_PASSWORD, &access)
            .await
            .status,
        200
    );
    app.clock.advance(Duration::minutes(15));
    for _ in 0..5 {
        assert_eq!(
            attempt(&app, ADMIN_USERNAME, "wrong password!", &access)
                .await
                .status,
            401
        );
    }
    let locked = attempt(&app, ADMIN_USERNAME, ADMIN_PASSWORD, &access).await;
    assert_eq!(locked.status, 401);
    assert_eq!(
        locked.text,
        attempt(&app, "nobody", "x", &access).await.text
    );
    let locked_at = |offset: Duration| {
        let now = app.clock.now_at(offset);
        let pool = app.pool.clone();
        async move {
            attempts::locked(&pool, ADMIN_USERNAME, None, now)
                .await
                .unwrap()
        }
    };
    assert!(locked_at(Duration::minutes(15) - Duration::seconds(1)).await);
    assert!(!locked_at(Duration::minutes(15)).await);
    app.clock.advance(Duration::minutes(15));
    assert_eq!(
        attempt(&app, ADMIN_USERNAME, ADMIN_PASSWORD, &access)
            .await
            .status,
        200
    );
    app.stop().await;
}

#[tokio::test]
async fn twenty_failures_from_one_address_block_it_for_fifteen_minutes() {
    let app = TestApp::start().await;
    let attacker = from("203.0.113.7", ACCESS_EMAIL);
    for index in 0..19 {
        let username = format!("guess{index}");
        assert_eq!(
            attempt(&app, &username, "wrong password!", &attacker)
                .await
                .status,
            401
        );
    }
    assert_eq!(
        attempt(&app, ADMIN_USERNAME, ADMIN_PASSWORD, &attacker)
            .await
            .status,
        200
    );
    assert_eq!(
        attempt(&app, "guess19", "wrong password!", &attacker)
            .await
            .status,
        401
    );
    assert_eq!(
        attempt(&app, ADMIN_USERNAME, ADMIN_PASSWORD, &attacker)
            .await
            .status,
        401
    );
    let elsewhere = from("198.51.100.4", ACCESS_EMAIL);
    assert_eq!(
        attempt(&app, ADMIN_USERNAME, ADMIN_PASSWORD, &elsewhere)
            .await
            .status,
        200
    );
    app.clock
        .advance(Duration::minutes(15) + Duration::seconds(1));
    assert_eq!(
        attempt(&app, ADMIN_USERNAME, ADMIN_PASSWORD, &attacker)
            .await
            .status,
        200
    );
    let address: Option<String> =
        sqlx::query_scalar("select host(address) from login_attempts where username = 'guess0'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert_eq!(address.as_deref(), Some("203.0.113.7"));
    app.stop().await;
}

#[tokio::test]
async fn sign_ins_and_failures_are_audited_with_the_username_tried() {
    let app = TestApp::start().await;
    let access = from("192.0.2.9", ACCESS_EMAIL);
    attempt(&app, "nobody", "wrong password!", &access).await;
    attempt(&app, ADMIN_USERNAME, ADMIN_PASSWORD, &access).await;
    let rows: Vec<Audited> = sqlx::query_as(
        "select action, actor_username, access_email, host(address), actor_id is not null \
         from audit_events where action like 'sign_in%' order by id",
    )
    .fetch_all(&app.pool)
    .await
    .unwrap();
    let expected = |action: &str, username: &str, actor: bool| {
        (
            action.to_string(),
            Some(username.to_string()),
            Some(ACCESS_EMAIL.to_string()),
            Some("192.0.2.9".to_string()),
            actor,
        )
    };
    assert_eq!(
        rows,
        [
            expected("sign_in_failed", "nobody", false),
            expected("sign_in", "admin", true)
        ]
    );
    app.stop().await;
}

#[tokio::test]
async fn a_hash_below_the_plans_parameters_is_upgraded_at_the_next_sign_in() {
    let app = TestApp::start().await;
    let weak = argon2::Argon2::new(
        argon2::Algorithm::Argon2id,
        argon2::Version::V0x13,
        argon2::Params::new(8 * 1024, 1, 1, None).unwrap(),
    );
    let salt = argon2::password_hash::SaltString::encode_b64(&[9; 16]).unwrap();
    let phc = argon2::PasswordHasher::hash_password(&weak, ADMIN_PASSWORD.as_bytes(), &salt)
        .unwrap()
        .to_string();
    sqlx::query("update users set password_hash = $1 where username = 'admin'")
        .bind(&phc)
        .execute(&app.pool)
        .await
        .unwrap();
    app.admin().await;
    let stored: String =
        sqlx::query_scalar("select password_hash from users where username = 'admin'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(
        stored.starts_with("$argon2id$v=19$m=19456,t=2,p=1$"),
        "{stored}"
    );
    assert!(ssp_app::auth::password::verify(ADMIN_PASSWORD, &stored));
    app.admin().await;
    app.stop().await;
}
