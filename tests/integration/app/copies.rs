#[path = "copies/access.rs"]
mod access;
#[path = "copies/guards.rs"]
mod guards;
#[path = "copies/independence.rs"]
mod independence;
#[path = "copies/names.rs"]
mod names;
#[path = "copies/races.rs"]
mod races;
#[path = "copies/support.rs"]
pub mod support;

use crate::app::START;
use crate::strategy::{STRATEGIES, edited, example_a};
use reqwest::Method;
use serde_json::json;
use ssp_app::clock::Clock;
use support::*;
use time::Duration;

#[tokio::test]
async fn the_latest_stored_version_is_given_to_the_receiver_as_version_one() {
    let world = world().await;
    let latest = edited(|spec| spec["parameters"]["sl_pct"]["value"] = json!(30));
    let added = world
        .app
        .call(
            Method::POST,
            &format!("{STRATEGIES}/{}/versions", world.source),
            &world.alice.0,
            Some(json!({"spec": latest})),
        )
        .await;
    assert_eq!(added.status, 201, "{}", added.text);
    let renamed = world.app.call(
        Method::PATCH,
        &format!("{STRATEGIES}/{}", world.source),
        &world.alice.0,
        Some(json!({"name": "current row name", "description": "current description", "archived": true})),
    ).await;
    assert_eq!(renamed.status, 200, "{}", renamed.text);
    let original = source_record(&world.app, world.source).await;
    let research = related(&world.app).await;
    world.app.clock.advance(Duration::seconds(11));
    let reply = copy(&world.app, &world.alice.0, world.source, " BOB ", None).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = copied_id(&reply);
    assert_ne!(id, world.source);
    assert_eq!(id.get_version_num(), 7);
    assert_eq!(reply.body, json!({"strategy_id": id, "version": 1}));
    let read = read(&world.app, &world.bob.0, id).await;
    assert_eq!(read.status, 200, "{}", read.text);
    assert_eq!(read.body["name"], "current row name");
    assert_eq!(read.body["description"], "current description");
    assert_eq!(read.body["archived"], false);
    assert_eq!(read.body["latest_version"], 1);
    assert_eq!(read.body["versions"].as_array().unwrap().len(), 1);
    assert_eq!(
        read.body["copied_from"],
        provenance(world.source, 2, Some("alice"))
    );
    let stored = version(&world.app, &world.bob.0, id, 1).await;
    assert_eq!(stored.status, 200, "{}", stored.text);
    assert_eq!(stored.body["spec"], latest);
    assert_eq!(stored.body["schema_version"], 1);
    assert_eq!(
        stored.body["created_ts"].as_i64(),
        Some(((START + Duration::seconds(11)).unix_timestamp_nanos() / 1_000_000) as i64)
    );
    let meta = version_metadata(&world.app, id).await;
    assert_eq!(meta, [(1, world.bob.1.id, world.alice.1.id, latest, 1)]);
    let row: (uuid::Uuid, time::OffsetDateTime, time::OffsetDateTime) =
        sqlx::query_as("select owner_id, created_at, updated_at from strategies where id = $1")
            .bind(id)
            .fetch_one(&world.app.pool)
            .await
            .unwrap();
    assert_eq!(
        row,
        (world.bob.1.id, world.app.clock.now(), world.app.clock.now())
    );
    let list = world
        .app
        .call(Method::GET, STRATEGIES, &world.bob.0, None)
        .await;
    assert_eq!(list.status, 200, "{}", list.text);
    assert_eq!(list.body["total"], 1);
    assert_eq!(list.body["items"][0]["runs"], 0);
    assert_eq!(
        list.body["items"][0]["copied_from"],
        provenance(world.source, 2, Some("alice"))
    );
    assert_eq!(source_record(&world.app, world.source).await, original);
    assert_eq!(related(&world.app).await, research);
    world.app.stop().await;
}

#[tokio::test]
async fn an_explicit_immutable_version_keeps_its_entire_spec_and_schema() {
    let world = world().await;
    let newer = edited(|spec| spec["parameters"]["sl_pct"]["value"] = json!(35));
    let added = world
        .app
        .call(
            Method::POST,
            &format!("{STRATEGIES}/{}/versions", world.source),
            &world.alice.0,
            Some(json!({"spec": newer})),
        )
        .await;
    assert_eq!(added.status, 201, "{}", added.text);
    let original = source_record(&world.app, world.source).await;
    let reply = copy(&world.app, &world.alice.0, world.source, "bob", Some(1)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = copied_id(&reply);
    let first = version(&world.app, &world.bob.0, id, 1).await;
    assert_eq!(first.status, 200, "{}", first.text);
    assert_eq!(first.body["spec"], example_a());
    assert_eq!(first.body["schema_version"], 1);
    assert_eq!(
        read(&world.app, &world.bob.0, id).await.body["copied_from"],
        provenance(world.source, 1, Some("alice"))
    );
    assert_eq!(version(&world.app, &world.bob.0, id, 2).await.status, 404);
    assert_eq!(source_record(&world.app, world.source).await, original);
    world.app.stop().await;
}
