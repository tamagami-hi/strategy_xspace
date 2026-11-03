use super::support::*;
use crate::strategy::{STRATEGIES, create, edited, example_a};
use reqwest::Method;
use serde_json::json;
use std::collections::BTreeSet;

#[tokio::test]
async fn the_free_source_name_is_used_then_the_first_free_copy_suffix() {
    let world = world().await;
    let occupied = create(&world.app, &world.bob.0, "straddle (copy 2)", example_a()).await;
    assert_eq!(occupied.status, 201, "{}", occupied.text);
    let original = source_record(&world.app, world.source).await;
    for expected in ["straddle", "straddle (copy)", "straddle (copy 3)"] {
        let reply = copy(&world.app, &world.alice.0, world.source, "bob", None).await;
        assert_eq!(reply.status, 201, "{}", reply.text);
        let id = copied_id(&reply);
        assert_eq!(
            read(&world.app, &world.bob.0, id).await.body["name"],
            expected
        );
        assert_eq!(
            version(&world.app, &world.bob.0, id, 1).await.body["spec"],
            example_a()
        );
    }
    let other = create(&world.app, &world.grace.0, "straddle", example_a()).await;
    assert_eq!(other.status, 201, "{}", other.text);
    let archived = world
        .app
        .call(
            Method::PATCH,
            &format!("{STRATEGIES}/{}", other.body["id"].as_str().unwrap()),
            &world.grace.0,
            Some(json!({"archived": true})),
        )
        .await;
    assert_eq!(archived.status, 200, "{}", archived.text);
    let given = copy(&world.app, &world.alice.0, world.source, "grace", None).await;
    assert_eq!(given.status, 201, "{}", given.text);
    assert_eq!(
        read(&world.app, &world.grace.0, copied_id(&given))
            .await
            .body["name"],
        "straddle (copy)"
    );
    assert_eq!(source_record(&world.app, world.source).await, original);
    world.app.stop().await;
}

#[tokio::test]
async fn collision_suffixes_keep_two_hundred_unicode_characters_and_the_exact_spec() {
    let world = world().await;
    let name = format!("{}🙂", "界".repeat(199));
    let spec = edited(|spec| spec["name"] = json!(name));
    let source = create(&world.app, &world.alice.0, &name, spec.clone()).await;
    assert_eq!(source.status, 201, "{}", source.text);
    let id = source.body["id"].as_str().unwrap().parse().unwrap();
    let expected = [
        name.clone(),
        format!("{} (copy)", "界".repeat(193)),
        format!("{} (copy 2)", "界".repeat(191)),
    ];
    for expected in expected {
        let given = copy(&world.app, &world.alice.0, id, "bob", None).await;
        assert_eq!(given.status, 201, "{}", given.text);
        let copy_id = copied_id(&given);
        let read = read(&world.app, &world.bob.0, copy_id).await;
        let actual = read.body["name"].as_str().unwrap();
        assert_eq!(actual, expected);
        assert_eq!(actual.chars().count(), 200);
        let copied = version(&world.app, &world.bob.0, copy_id, 1).await;
        assert_eq!(copied.body["spec"], spec);
        assert_eq!(copied.body["spec"]["name"], name);
    }
    world.app.stop().await;
}

#[tokio::test]
async fn concurrent_copies_of_one_source_have_distinct_names_and_complete_versions() {
    let world = world().await;
    let original = source_record(&world.app, world.source).await;
    let requests = tokio::join!(
        copy(&world.app, &world.alice.0, world.source, "bob", None),
        copy(&world.app, &world.alice.0, world.source, "bob", None),
        copy(&world.app, &world.alice.0, world.source, "bob", None),
        copy(&world.app, &world.alice.0, world.source, "bob", None),
    );
    let mut ids = BTreeSet::new();
    let mut names = BTreeSet::new();
    for reply in [requests.0, requests.1, requests.2, requests.3] {
        assert_eq!(reply.status, 201, "{}", reply.text);
        let id = copied_id(&reply);
        assert!(ids.insert(id));
        let read = read(&world.app, &world.bob.0, id).await;
        names.insert(read.body["name"].as_str().unwrap().to_string());
        assert_eq!(
            read.body["copied_from"],
            provenance(world.source, 1, Some("alice"))
        );
        assert_eq!(
            version_metadata(&world.app, id).await,
            [(1, world.bob.1.id, world.alice.1.id, example_a(), 1)]
        );
    }
    assert_eq!(
        names,
        BTreeSet::from(
            [
                "straddle",
                "straddle (copy)",
                "straddle (copy 2)",
                "straddle (copy 3)"
            ]
            .map(str::to_string)
        )
    );
    assert_eq!(source_record(&world.app, world.source).await, original);
    world.app.stop().await;
}

#[tokio::test]
async fn concurrent_different_owners_with_the_same_name_share_only_the_receiver_name_space() {
    let world = world().await;
    let grace_spec = edited(|spec| spec["parameters"]["sl_pct"]["value"] = json!(32));
    let source = create(&world.app, &world.grace.0, "straddle", grace_spec.clone()).await;
    assert_eq!(source.status, 201, "{}", source.text);
    let grace_id = source.body["id"].as_str().unwrap().parse().unwrap();
    let (alice, grace) = tokio::join!(
        copy(&world.app, &world.alice.0, world.source, "bob", None),
        copy(&world.app, &world.grace.0, grace_id, "bob", None),
    );
    let mut names = BTreeSet::new();
    for (reply, source, creator, spec) in [
        (alice, world.source, world.alice.1.id, example_a()),
        (grace, grace_id, world.grace.1.id, grace_spec),
    ] {
        assert_eq!(reply.status, 201, "{}", reply.text);
        let id = copied_id(&reply);
        let row = read(&world.app, &world.bob.0, id).await;
        names.insert(row.body["name"].as_str().unwrap().to_string());
        assert_eq!(row.body["copied_from"]["strategy_id"], source.to_string());
        assert_eq!(
            version_metadata(&world.app, id).await,
            [(1, world.bob.1.id, creator, spec, 1)]
        );
    }
    assert_eq!(
        names,
        BTreeSet::from(["straddle", "straddle (copy)"].map(str::to_string))
    );
    world.app.stop().await;
}
