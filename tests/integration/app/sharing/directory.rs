use super::support::{DIRECTORY, get};
use crate::app::Auth;
use crate::isolation::{caller_of, world};
use reqwest::Method;
use serde_json::{Value, json};

fn usernames(items: &Value) -> Vec<&str> {
    items
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["username"].as_str().unwrap())
        .collect()
}

#[tokio::test]
async fn the_directory_names_every_active_account_but_the_callers_own_by_username() {
    let world = world().await;
    let app = &world.app;
    app.user(&world.admin.0, "carl").await;
    app.user(&world.admin.0, "zed").await;
    let zed = caller_of(app, "zed").await;
    let disabled = app
        .call(
            Method::PATCH,
            &format!("/api/v1/admin/users/{}", zed.id),
            &world.admin.0,
            Some(json!({"active": false})),
        )
        .await;
    assert_eq!(disabled.status, 200, "{}", disabled.text);
    let reply = get(app, &world.alice.0, DIRECTORY).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let items = &reply.body["items"];
    assert_eq!(usernames(items), ["admin", "bob", "carl", "grace"]);
    for item in items.as_array().unwrap() {
        let username = item["username"].as_str().unwrap();
        let expected = caller_of(app, username).await.id;
        assert_eq!(item, &json!({"id": expected, "username": username}));
    }
    let admin = get(app, &world.admin.0, DIRECTORY).await;
    assert_eq!(
        usernames(&admin.body["items"]),
        ["alice", "bob", "carl", "grace"]
    );
    let grace = get(app, &world.grace.0, DIRECTORY).await;
    assert_eq!(
        usernames(&grace.body["items"]),
        ["admin", "alice", "bob", "carl"]
    );
    world.app.stop().await;
}

#[tokio::test]
async fn the_directory_needs_a_live_session() {
    let world = world().await;
    let no_session = Auth::email("alice@example.com");
    let reply = get(&world.app, &no_session, DIRECTORY).await;
    assert_eq!(reply.status, 401, "{}", reply.text);
    assert_eq!(reply.body["error"]["code"], "session_expired");
    world.app.stop().await;
}
