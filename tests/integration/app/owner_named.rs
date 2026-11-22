use crate::app::{Auth, Reply, TestApp};
use crate::runs::{RUNS, post_run, run_body, started, strategy_of};
use crate::strategy::STRATEGIES;
use reqwest::Method;
use serde_json::json;
use uuid::Uuid;

async fn read(app: &TestApp, auth: &Auth, path: &str) -> Reply {
    app.call(Method::GET, path, auth, None).await
}

#[tokio::test]
async fn a_run_names_its_owner_to_the_owner_a_grantee_and_the_admin_and_404s_a_stranger() {
    let app = started().await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let bob = app.user(&admin, "bob").await;
    let cat = app.user(&admin, "cat").await;
    let strategy = strategy_of(&app, &ann, "straddle", "NIFTY").await;
    let queued = post_run(&app, &ann, run_body(strategy, "2026-09-01", "2026-10-29")).await;
    assert_eq!(queued.status, 202, "{}", queued.text);
    let run: Uuid = queued.body["run_id"].as_str().unwrap().parse().unwrap();
    let path = format!("{RUNS}/{run}");
    let share = json!({"grantee_username": "cat"});
    let shared = app
        .call(Method::POST, &format!("{path}/shares"), &ann, Some(share))
        .await;
    assert_eq!(shared.status, 201, "{}", shared.text);
    for (who, auth) in [("owner", &ann), ("grantee", &cat), ("admin", &admin)] {
        let reply = read(&app, auth, &path).await;
        assert_eq!(reply.status, 200, "{who}: {}", reply.text);
        assert_eq!(reply.body["owner"], json!({"username": "ann"}), "{who}");
    }
    let stranger = read(&app, &bob, &path).await;
    assert_eq!(stranger.status, 404, "{}", stranger.text);
    assert_eq!(stranger.body.get("owner"), None);
    app.stop().await;
}

#[tokio::test]
async fn a_strategy_names_its_owner_to_the_owner_and_the_admin_and_404s_anyone_else() {
    let app = started().await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let bob = app.user(&admin, "bob").await;
    let cat = app.user(&admin, "cat").await;
    let strategy = strategy_of(&app, &ann, "straddle", "NIFTY").await;
    let path = format!("{STRATEGIES}/{strategy}");
    for (who, auth) in [("owner", &ann), ("admin", &admin)] {
        let reply = read(&app, auth, &path).await;
        assert_eq!(reply.status, 200, "{who}: {}", reply.text);
        assert_eq!(reply.body["owner_username"], "ann", "{who}");
    }
    let renamed = app
        .call(Method::PATCH, &path, &ann, Some(json!({"name": "renamed"})))
        .await;
    assert_eq!(renamed.status, 200, "{}", renamed.text);
    assert_eq!(renamed.body["owner_username"], "ann");
    let given = app
        .call(
            Method::POST,
            &format!("{path}/copy"),
            &ann,
            Some(json!({"grantee_username": "cat"})),
        )
        .await;
    assert_eq!(given.status, 201, "{}", given.text);
    for (who, auth) in [("stranger", &bob), ("copy's grantee", &cat)] {
        let reply = read(&app, auth, &path).await;
        assert_eq!(reply.status, 404, "{who}: {}", reply.text);
        assert_eq!(reply.body.get("owner_username"), None, "{who}");
    }
    let copy = given.body["strategy_id"].as_str().unwrap();
    let theirs = read(&app, &cat, &format!("{STRATEGIES}/{copy}")).await;
    assert_eq!(theirs.status, 200, "{}", theirs.text);
    assert_eq!(
        (
            &theirs.body["owner_username"],
            &theirs.body["copied_from"]["owner_username"]
        ),
        (&json!("cat"), &json!("ann"))
    );
    app.stop().await;
}
