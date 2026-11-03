use super::support::*;
use crate::strategy::STRATEGIES;
use reqwest::Method;
use serde_json::json;
use uuid::Uuid;

#[tokio::test]
async fn missing_or_disabled_receivers_leave_every_source_and_copy_row_unchanged() {
    let world = world().await;
    let before = snapshot(&world.app).await;
    for name in ["missing", " ", "bob' OR true --"] {
        let reply = copy(&world.app, &world.alice.0, world.source, name, None).await;
        assert_eq!(code(&reply), (404, Some("not_found")), "{}", reply.text);
    }
    sqlx::query("update users set active = false where id = $1")
        .bind(world.bob.1.id)
        .execute(&world.app.pool)
        .await
        .unwrap();
    let refused = copy(&world.app, &world.alice.0, world.source, "bob", None).await;
    assert_eq!(code(&refused), (404, Some("not_found")), "{}", refused.text);
    assert_eq!(snapshot(&world.app).await, before);
    let allowed = copy(&world.app, &world.alice.0, world.source, "grace", None).await;
    assert_eq!(allowed.status, 201, "{}", allowed.text);
    world.app.stop().await;
}

#[tokio::test]
async fn a_copy_needs_a_real_source_and_a_positive_stored_version() {
    let world = world().await;
    let path = format!("{STRATEGIES}/{}/copy", world.source);
    let before = snapshot(&world.app).await;
    for version in [0, -1] {
        let refused = copy(
            &world.app,
            &world.alice.0,
            world.source,
            "bob",
            Some(version),
        )
        .await;
        assert_eq!(
            code(&refused),
            (400, Some("validation_failed")),
            "{}",
            refused.text
        );
        assert_eq!(refused.body["error"]["details"][0]["path"], "version");
    }
    for version in [json!(1.5), json!("1"), json!(2_147_483_648_i64)] {
        let reply = world
            .app
            .call(
                Method::POST,
                &path,
                &world.alice.0,
                Some(json!({"grantee_username": "bob", "version": version})),
            )
            .await;
        assert_eq!(code(&reply), (400, Some("bad_request")), "{}", reply.text);
    }
    for version in [2, i32::MAX] {
        let refused = copy(
            &world.app,
            &world.alice.0,
            world.source,
            "bob",
            Some(version),
        )
        .await;
        assert_eq!(code(&refused), (404, Some("not_found")), "{}", refused.text);
    }
    let missing = copy(&world.app, &world.alice.0, Uuid::now_v7(), "bob", None).await;
    assert_eq!(code(&missing), (404, Some("not_found")));
    let malformed = world
        .app
        .call(
            Method::POST,
            &format!("{STRATEGIES}/not-a-uuid/copy"),
            &world.alice.0,
            Some(json!({"grantee_username": "bob"})),
        )
        .await;
    assert_eq!(code(&malformed), (404, Some("not_found")));
    assert_eq!(snapshot(&world.app).await, before);
    let allowed = copy(&world.app, &world.alice.0, world.source, "bob", Some(1)).await;
    assert_eq!(allowed.status, 201, "{}", allowed.text);
    world.app.stop().await;
}

#[tokio::test]
async fn a_request_cannot_choose_an_owner_id_name_spec_or_provenance() {
    let world = world().await;
    let path = format!("{STRATEGIES}/{}/copy", world.source);
    let before = snapshot(&world.app).await;
    for (field, value) in [
        ("owner_id", json!(world.alice.1.id)),
        ("id", json!(world.source)),
        ("strategy_id", json!(world.source)),
        ("spec", json!({})),
        ("name", json!("a chosen name")),
        ("copied_from_version", json!(99)),
    ] {
        let mut body = json!({"grantee_username": "bob"});
        body[field] = value;
        let reply = world
            .app
            .call(Method::POST, &path, &world.alice.0, Some(body))
            .await;
        assert_eq!(
            code(&reply),
            (400, Some("bad_request")),
            "{field}: {}",
            reply.text
        );
    }
    for body in [
        json!({}),
        json!({"grantee_username": 12}),
        json!({"grantee_username": null}),
    ] {
        let reply = world
            .app
            .call(Method::POST, &path, &world.alice.0, Some(body))
            .await;
        assert_eq!(code(&reply), (400, Some("bad_request")), "{}", reply.text);
    }
    let nul = copy(&world.app, &world.alice.0, world.source, "bo\0b", None).await;
    assert_eq!(code(&nul), (400, Some("validation_failed")), "{}", nul.text);
    assert_eq!(snapshot(&world.app).await, before);
    let allowed = copy(&world.app, &world.alice.0, world.source, "bob", None).await;
    assert_eq!(allowed.status, 201, "{}", allowed.text);
    world.app.stop().await;
}
