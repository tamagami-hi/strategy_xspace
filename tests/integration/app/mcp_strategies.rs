use crate::app::TestApp;
use crate::mcp::{answer, connect_as, reader};
use crate::strategy::{STRATEGIES, create, edited, example_a};
use reqwest::Method;
use serde_json::json;

#[tokio::test]
async fn the_strategy_tools_answer_as_their_routes_and_a_wrong_document_is_not_an_error() {
    let app = TestApp::start().await;
    let (ann, _) = reader(&app, "ann").await;
    let made = create(&app, &ann, "Straddle", example_a()).await;
    assert_eq!(made.status, 201, "{}", made.text);
    let id = made.body["id"].as_str().unwrap().to_string();
    let client = connect_as(&app, "ann", "ann.access").await;
    let listed = app
        .call(
            Method::GET,
            &format!("{STRATEGIES}?order=newest&limit=20"),
            &ann,
            None,
        )
        .await;
    assert_eq!(
        answer(&client, "list_strategies", json!({})).await,
        listed.body
    );
    let read = app
        .call(Method::GET, &format!("{STRATEGIES}/{id}"), &ann, None)
        .await;
    assert_eq!(
        answer(&client, "get_strategy", json!({"strategy_id": id})).await,
        read.body
    );
    let version = app
        .call(
            Method::GET,
            &format!("{STRATEGIES}/{id}/versions/1"),
            &ann,
            None,
        )
        .await;
    assert_eq!(version.status, 200, "{}", version.text);
    assert_eq!(
        answer(
            &client,
            "get_strategy_version",
            json!({"strategy_id": id, "version": 1})
        )
        .await,
        version.body
    );
    let right = app
        .call(
            Method::POST,
            &format!("{STRATEGIES}/validate"),
            &ann,
            Some(json!({"spec": example_a()})),
        )
        .await;
    assert_eq!(right.status, 200, "{}", right.text);
    assert_eq!(
        answer(&client, "validate_strategy", json!({"spec": example_a()})).await,
        right.body
    );
    let wrong = edited(|spec| {
        spec.as_object_mut().unwrap().remove("legs");
    });
    let checked = answer(&client, "validate_strategy", json!({"spec": wrong})).await;
    assert_eq!(checked["valid"], false, "{checked}");
    let issues = checked["issues"].as_array().unwrap();
    assert!(!issues.is_empty());
    for issue in issues {
        for field in ["path", "problem", "message"] {
            assert!(issue.get(field).is_some(), "{issue}");
        }
    }
    let holdout = answer(&client, "get_holdout", json!({"strategy_id": id})).await;
    assert!(holdout["holdout"].is_null());
    assert!(holdout["note"].as_str().unwrap().contains("no hold-out"));
    app.stop().await;
}

#[tokio::test]
async fn another_users_strategy_reads_as_one_that_does_not_exist() {
    let app = TestApp::start().await;
    let (ann, _) = reader(&app, "ann").await;
    let made = create(&app, &ann, "Straddle", example_a()).await;
    let id = made.body["id"].as_str().unwrap().to_string();
    let admin = app.admin().await;
    app.user(&admin, "bob").await;
    let bob = connect_as(&app, "bob", "bob.access").await;
    let theirs = crate::mcp::refusal(&bob, "get_strategy", json!({"strategy_id": id})).await;
    let none = crate::mcp::refusal(
        &bob,
        "get_strategy",
        json!({"strategy_id": "0190a0a0-0000-7000-8000-000000000001"}),
    )
    .await;
    assert_eq!(theirs["error"]["code"], "not_found");
    assert_eq!(theirs, none);
    let listed = answer(&bob, "list_strategies", json!({})).await;
    assert!(!listed.to_string().contains(&id));
    let bad = crate::mcp::refusal(&bob, "get_strategy", json!({"strategy_id": "../admin"})).await;
    assert_eq!(bad["error"]["code"], "bad_arguments");
    app.stop().await;
}
