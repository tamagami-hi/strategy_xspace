use crate::app::{ADMIN_USERNAME, TestApp};
use reqwest::Method;
use serde_json::json;
use ssp_app::auth::password;

#[tokio::test]
async fn the_admin_creates_a_user_who_signs_in_once_with_the_one_time_password() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let (user, one_time) = app
        .create_user(&admin, " Teammate ", "Teammate@Example.com")
        .await;
    assert_eq!(user["username"], "teammate");
    assert_eq!(user["email"], "teammate@example.com");
    assert_eq!(user["role"], "user");
    assert_eq!(user["active"], true);
    assert_eq!(user["must_change_password"], true);
    assert_eq!(one_time.len(), 24);
    let hash: String =
        sqlx::query_scalar("select password_hash from users where username = 'teammate'")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(password::verify(&one_time, &hash));
    let first = app
        .login("teammate", &one_time, "teammate@example.com")
        .await;
    let me = app.call(Method::GET, "/api/v1/auth/me", &first, None).await;
    assert_eq!(me.body["user"]["must_change_password"], true);
    let audited: (String, String, Option<String>) = sqlx::query_as(
        "select actor_username, target_id, detail->>'username' from audit_events \
         where action = 'user_created'",
    )
    .fetch_one(&app.pool)
    .await
    .unwrap();
    assert_eq!(audited.0, ADMIN_USERNAME);
    assert_eq!(audited.1, user["id"].as_str().unwrap());
    assert_eq!(audited.2.as_deref(), Some("teammate"));
    let detail: String =
        sqlx::query_scalar("select coalesce(string_agg(detail::text, ''), '') from audit_events")
            .fetch_one(&app.pool)
            .await
            .unwrap();
    assert!(!detail.contains(&one_time));
    app.stop().await;
}

#[tokio::test]
async fn a_user_on_an_admin_route_is_forbidden() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let user = app.user(&admin, "teammate").await;
    let list = app
        .call(Method::GET, "/api/v1/admin/users", &user, None)
        .await;
    assert_eq!(
        (list.status, list.body["error"]["code"].as_str()),
        (403, Some("forbidden"))
    );
    let body = json!({"username": "sneaky", "email": "sneaky@example.com"});
    let create = app
        .call(Method::POST, "/api/v1/admin/users", &user, Some(body))
        .await;
    assert_eq!(create.status, 403);
    app.stop().await;
}

#[tokio::test]
async fn a_taken_username_or_email_is_a_conflict() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    app.create_user(&admin, "teammate", "teammate@example.com")
        .await;
    for body in [
        json!({"username": "teammate", "email": "other@example.com"}),
        json!({"username": "other", "email": "teammate@example.com"}),
    ] {
        let reply = app
            .call(Method::POST, "/api/v1/admin/users", &admin, Some(body))
            .await;
        assert_eq!(
            (reply.status, reply.body["error"]["code"].as_str()),
            (409, Some("conflict"))
        );
    }
    app.stop().await;
}

#[tokio::test]
async fn a_malformed_username_and_email_are_refused_with_their_paths() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    let body = json!({"username": "x", "email": "nowhere"});
    let reply = app
        .call(Method::POST, "/api/v1/admin/users", &admin, Some(body))
        .await;
    assert_eq!(reply.status, 400);
    assert_eq!(reply.body["error"]["code"], "validation_failed");
    let paths: Vec<&str> = reply.body["error"]["details"]
        .as_array()
        .unwrap()
        .iter()
        .map(|detail| detail["path"].as_str().unwrap())
        .collect();
    assert_eq!(paths, ["username", "email"]);
    let missing = app
        .call(
            Method::POST,
            "/api/v1/admin/users",
            &admin,
            Some(json!({"username": "x"})),
        )
        .await;
    assert_eq!(missing.status, 400);
    assert_eq!(missing.body["error"]["code"], "bad_request");
    app.stop().await;
}

#[tokio::test]
async fn the_admin_lists_the_accounts_a_page_at_a_time() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    for name in ["first", "second", "third"] {
        app.create_user(&admin, name, &format!("{name}@example.com"))
            .await;
    }
    let first = app
        .call(Method::GET, "/api/v1/admin/users?limit=2", &admin, None)
        .await;
    assert_eq!(first.status, 200, "{}", first.text);
    assert_eq!(first.body["total"], 4);
    let names = |reply: &crate::app::Reply| -> Vec<String> {
        reply.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["username"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(names(&first), ["admin", "first"]);
    let cursor = first.body["next_cursor"].as_str().unwrap();
    let path = format!("/api/v1/admin/users?limit=2&cursor={cursor}");
    let second = app.call(Method::GET, &path, &admin, None).await;
    assert_eq!(names(&second), ["second", "third"]);
    assert!(second.body["next_cursor"].is_null());
    assert!(second.body["items"][0].get("password_hash").is_none());
    let bad = app
        .call(Method::GET, "/api/v1/admin/users?limit=0", &admin, None)
        .await;
    assert_eq!(bad.status, 400);
    app.stop().await;
}

#[tokio::test]
async fn rows_inserted_between_pages_neither_repeat_nor_skip_a_row_the_cursor_passes() {
    let app = TestApp::start().await;
    let admin = app.admin().await;
    for name in ["first", "second", "third", "fourth"] {
        app.create_user(&admin, name, &format!("{name}@example.com"))
            .await;
    }
    let page = async |cursor: Option<&str>| {
        let path = match cursor {
            None => "/api/v1/admin/users?limit=2".to_string(),
            Some(cursor) => format!("/api/v1/admin/users?limit=2&cursor={cursor}"),
        };
        let reply = app.call(Method::GET, &path, &admin, None).await;
        assert_eq!(reply.status, 200, "{}", reply.text);
        let names: Vec<String> = reply.body["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|item| item["username"].as_str().unwrap().to_string())
            .collect();
        (
            names,
            reply.body["next_cursor"].as_str().map(str::to_string),
        )
    };
    let (mut seen, mut cursor) = page(None).await;
    assert_eq!(seen, ["admin", "first"]);
    let (early, _) = app.create_user(&admin, "early", "early@example.com").await;
    sqlx::query("update users set created_at = created_at - interval '1 day' where id = $1")
        .bind(early["id"].as_str().unwrap().parse::<uuid::Uuid>().unwrap())
        .execute(&app.pool)
        .await
        .unwrap();
    app.create_user(&admin, "late", "late@example.com").await;
    while let Some(next) = cursor {
        let (names, after) = page(Some(&next)).await;
        seen.extend(names);
        cursor = after;
    }
    assert_eq!(
        seen,
        ["admin", "first", "second", "third", "fourth", "late"]
    );
    app.stop().await;
}
