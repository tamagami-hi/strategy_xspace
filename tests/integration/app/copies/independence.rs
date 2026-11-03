use super::support::*;
use crate::strategy::{STRATEGIES, edited, example_a};
use reqwest::Method;
use serde_json::{Value, json};

#[tokio::test]
async fn the_receiver_edits_the_copy_but_gains_no_source_access_or_research_family() {
    let world = world().await;
    seed_research(&world).await;
    let original = source_record(&world.app, world.source).await;
    let research = related(&world.app).await;
    let given = copy(&world.app, &world.alice.0, world.source, "bob", None).await;
    assert_eq!(given.status, 201, "{}", given.text);
    let id = copied_id(&given);
    let source = format!("{STRATEGIES}/{}", world.source);
    for (method, path, body) in [
        (Method::GET, source.clone(), None),
        (Method::GET, format!("{source}/versions/1"), None),
        (
            Method::PATCH,
            source.clone(),
            Some(json!({"name": "not mine"})),
        ),
        (
            Method::POST,
            format!("{source}/versions"),
            Some(json!({"spec": example_a()})),
        ),
        (Method::DELETE, source.clone(), None),
        (
            Method::POST,
            format!("{source}/copy"),
            Some(json!({"grantee_username": "grace"})),
        ),
    ] {
        let reply = world.app.call(method, &path, &world.bob.0, body).await;
        assert_eq!(code(&reply), (404, Some("not_found")), "{}", reply.text);
    }
    let renamed = world
        .app
        .call(
            Method::PATCH,
            &format!("{STRATEGIES}/{id}"),
            &world.bob.0,
            Some(json!({"name": "receiver's changes", "description": "independent"})),
        )
        .await;
    assert_eq!(renamed.status, 200, "{}", renamed.text);
    let own_spec = edited(|spec| spec["parameters"]["sl_pct"]["value"] = json!(31));
    let edit = world
        .app
        .call(
            Method::POST,
            &format!("{STRATEGIES}/{id}/versions"),
            &world.bob.0,
            Some(json!({"spec": own_spec})),
        )
        .await;
    assert_eq!(edit.status, 201, "{}", edit.text);
    assert_eq!(edit.body["version"], 2);
    assert_eq!(
        version(&world.app, &world.bob.0, id, 1).await.body["spec"],
        example_a()
    );
    assert_eq!(
        version(&world.app, &world.bob.0, id, 2).await.body["spec"],
        own_spec
    );
    assert_eq!(source_record(&world.app, world.source).await, original);
    assert_eq!(related(&world.app).await, research);
    assert_eq!(read(&world.app, &world.alice.0, id).await.status, 404);
    let chained = copy(&world.app, &world.bob.0, id, "grace", None).await;
    assert_eq!(chained.status, 201, "{}", chained.text);
    let next = copied_id(&chained);
    assert_eq!(
        read(&world.app, &world.grace.0, next).await.body["copied_from"],
        provenance(id, 2, Some("bob"))
    );
    assert_eq!(
        version(&world.app, &world.grace.0, next, 1).await.body["spec"],
        own_spec
    );
    assert_eq!(read(&world.app, &world.grace.0, id).await.status, 404);
    assert_eq!(related(&world.app).await, research);
    world.app.stop().await;
}

#[tokio::test]
async fn a_copy_survives_source_edits_and_deletion_with_its_saved_provenance() {
    let world = world().await;
    let given = copy(&world.app, &world.alice.0, world.source, "bob", None).await;
    assert_eq!(given.status, 201, "{}", given.text);
    let id = copied_id(&given);
    let new_source = edited(|spec| spec["parameters"]["sl_pct"]["value"] = json!(37));
    let edit = world
        .app
        .call(
            Method::POST,
            &format!("{STRATEGIES}/{}/versions", world.source),
            &world.alice.0,
            Some(json!({"spec": new_source})),
        )
        .await;
    assert_eq!(edit.status, 201, "{}", edit.text);
    assert_eq!(
        version(&world.app, &world.bob.0, id, 1).await.body["spec"],
        example_a()
    );
    let deleted = world
        .app
        .call(
            Method::DELETE,
            &format!("{STRATEGIES}/{}", world.source),
            &world.alice.0,
            None,
        )
        .await;
    assert_eq!(deleted.status, 204, "{}", deleted.text);
    assert_eq!(
        read(&world.app, &world.alice.0, world.source).await.status,
        404
    );
    let survived = read(&world.app, &world.bob.0, id).await;
    assert_eq!(survived.status, 200, "{}", survived.text);
    assert_eq!(
        survived.body["copied_from"],
        provenance(world.source, 1, None)
    );
    assert_eq!(
        version(&world.app, &world.bob.0, id, 1).await.body["spec"],
        example_a()
    );
    assert_ne!(survived.body["copied_from"], Value::Null);
    let renamed = world
        .app
        .call(
            Method::PATCH,
            &format!("{STRATEGIES}/{id}"),
            &world.bob.0,
            Some(json!({"name": "still mine"})),
        )
        .await;
    assert_eq!(renamed.status, 200, "{}", renamed.text);
    assert_eq!(
        world
            .app
            .call(
                Method::DELETE,
                &format!("{STRATEGIES}/{id}"),
                &world.bob.0,
                None
            )
            .await
            .status,
        204
    );
    world.app.stop().await;
}
