use super::support::*;
use crate::app::Auth;
use crate::strategy::{STRATEGIES, create, example_a};
use reqwest::Method;
use serde_json::json;

#[tokio::test]
async fn only_the_owner_copies_even_when_a_run_is_shared_or_the_caller_is_admin() {
    let world = world().await;
    seed_research(&world).await;
    let given = copy(&world.app, &world.alice.0, world.source, "bob", None).await;
    assert_eq!(given.status, 201, "{}", given.text);
    let before = snapshot(&world.app).await;
    for (name, auth) in [
        ("stranger", &world.bob.0),
        ("grantee", &world.grace.0),
        ("admin", &world.admin.0),
    ] {
        let refused = copy(&world.app, auth, world.source, "alice", None).await;
        assert_eq!(
            code(&refused),
            (404, Some("not_found")),
            "{name}: {}",
            refused.text
        );
    }
    assert_eq!(snapshot(&world.app).await, before);
    let audits: i64 =
        sqlx::query_scalar("select count(*) from audit_events where action = 'admin_opened'")
            .fetch_one(&world.app.pool)
            .await
            .unwrap();
    assert_eq!(audits, 0);
    for id in [world.source, copied_id(&given)] {
        let opened = read(&world.app, &world.admin.0, id).await;
        assert_eq!(opened.status, 200, "{}", opened.text);
    }
    let audits: i64 =
        sqlx::query_scalar("select count(*) from audit_events where action = 'admin_opened'")
            .fetch_one(&world.app.pool)
            .await
            .unwrap();
    assert_eq!(audits, 2);
    let own = create(&world.app, &world.admin.0, "admin source", example_a()).await;
    assert_eq!(own.status, 201, "{}", own.text);
    let id = own.body["id"].as_str().unwrap().parse().unwrap();
    let allowed = copy(&world.app, &world.admin.0, id, "bob", None).await;
    assert_eq!(allowed.status, 201, "{}", allowed.text);
    assert_eq!(
        version_metadata(&world.app, copied_id(&allowed)).await[0].1,
        world.bob.1.id
    );
    world.app.stop().await;
}

#[tokio::test]
async fn copies_require_access_a_live_bound_session_and_that_sessions_csrf() {
    let world = world().await;
    let path = format!("{STRATEGIES}/{}/copy", world.source);
    let body = Some(json!({"grantee_username": "bob"}));
    let no_access = Auth {
        email: None,
        ..world.alice.0.clone()
    };
    let no_session = Auth::email("alice@example.com");
    let wrong_csrf = Auth {
        csrf: world.bob.0.csrf.clone(),
        ..world.alice.0.clone()
    };
    let expired = Auth {
        cookie: Some("not-a-session".to_string()),
        ..world.alice.0.clone()
    };
    let before = snapshot(&world.app).await;
    for (auth, status, error) in [
        (&no_access, 401, "access_required"),
        (&no_session, 401, "session_expired"),
        (&expired, 401, "session_expired"),
        (&world.alice.0.without_csrf(), 403, "csrf"),
        (&wrong_csrf, 403, "csrf"),
    ] {
        let reply = world
            .app
            .call(Method::POST, &path, auth, body.clone())
            .await;
        assert_eq!(code(&reply), (status, Some(error)), "{}", reply.text);
        assert!(
            reply.headers["content-type"]
                .to_str()
                .unwrap()
                .starts_with("application/json")
        );
    }
    let forged = world
        .app
        .http_with_jwt(Method::POST, &path, "not.a.jwt", &world.alice.0)
        .await;
    assert_eq!(code(&forged), (401, Some("access_required")));
    assert_eq!(snapshot(&world.app).await, before);
    let allowed = copy(&world.app, &world.alice.0, world.source, "bob", None).await;
    assert_eq!(allowed.status, 201, "{}", allowed.text);
    let mismatched = world.alice.0.as_email("grace@example.com");
    let refused = world.app.call(Method::POST, &path, &mismatched, body).await;
    assert_eq!(
        code(&refused),
        (401, Some("identity_mismatch")),
        "{}",
        refused.text
    );
    assert_eq!(
        copy(&world.app, &world.alice.0, world.source, "bob", None)
            .await
            .status,
        401
    );
    world.app.stop().await;
}
