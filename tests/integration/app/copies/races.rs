use super::support::*;
use crate::strategy::{create, example_a};
use serde_json::json;
use std::time::Duration;

#[tokio::test]
async fn a_name_won_by_a_concurrent_create_is_retried_without_aborting_the_copy() {
    let world = world().await;
    sqlx::raw_sql(
        "create function copy_name_gate() returns trigger language plpgsql as $$ begin \
         if new.copied_from_strategy_id is not null then perform pg_advisory_xact_lock(74501); \
         end if; return new; end $$; create trigger copy_name_gate before insert on strategies \
         for each row execute function copy_name_gate()",
    )
    .execute(&world.app.pool)
    .await
    .unwrap();
    let mut blocker = world.app.pool.begin().await.unwrap();
    sqlx::query("select pg_advisory_xact_lock(74501)")
        .execute(&mut *blocker)
        .await
        .unwrap();
    let requests = async {
        tokio::join!(
            copy(&world.app, &world.alice.0, world.source, "bob", None),
            async {
                let created = create(&world.app, &world.bob.0, "straddle", example_a()).await;
                blocker.commit().await.unwrap();
                created
            },
        )
    };
    let outcome = tokio::time::timeout(Duration::from_secs(30), requests).await;
    assert!(
        outcome.is_ok(),
        "copy and ordinary creation must not deadlock on the receiver row"
    );
    let (copied, occupied) = outcome.unwrap();
    assert_eq!(copied.status, 201, "{}", copied.text);
    assert_eq!(occupied.status, 201, "{}", occupied.text);
    let id = copied_id(&copied);
    assert_eq!(
        read(&world.app, &world.bob.0, id).await.body["name"],
        "straddle (copy)"
    );
    assert_eq!(
        version(&world.app, &world.bob.0, id, 1).await.body["spec"],
        example_a()
    );
    let listed = rows(&world.app, "strategies").await;
    assert_eq!(listed.as_array().unwrap().len(), 3);
    assert_eq!(
        rows(&world.app, "strategy_versions")
            .await
            .as_array()
            .unwrap()
            .len(),
        3
    );
    world.app.stop().await;
}

#[tokio::test]
async fn a_version_insert_failure_rolls_back_the_copy_name_owner_and_provenance() {
    let world = world().await;
    seed_research(&world).await;
    let before = snapshot(&world.app).await;
    let mut research = before.clone();
    research.as_object_mut().unwrap().remove("strategies");
    research
        .as_object_mut()
        .unwrap()
        .remove("strategy_versions");
    sqlx::raw_sql(
        "create function refuse_copy_version() returns trigger language plpgsql as $$ begin \
         if new.owner_id <> new.created_by then raise exception 'deliberate copy version failure'; \
         end if; return new; end $$; create trigger refuse_copy_version before insert on \
         strategy_versions for each row execute function refuse_copy_version()",
    )
    .execute(&world.app.pool)
    .await
    .unwrap();
    let failed = copy(&world.app, &world.alice.0, world.source, "bob", None).await;
    assert_eq!(code(&failed), (500, Some("internal")), "{}", failed.text);
    assert_eq!(failed.body["error"]["message"], "internal error");
    assert!(failed.body["error"]["request_id"].is_string());
    assert!(!failed.text.contains("deliberate copy version failure"));
    assert_eq!(snapshot(&world.app).await, before);
    sqlx::raw_sql("drop trigger refuse_copy_version on strategy_versions; drop function refuse_copy_version()")
        .execute(&world.app.pool).await.unwrap();
    let recovered = copy(&world.app, &world.alice.0, world.source, "bob", None).await;
    assert_eq!(recovered.status, 201, "{}", recovered.text);
    assert_eq!(
        read(&world.app, &world.bob.0, copied_id(&recovered))
            .await
            .body["name"],
        "straddle"
    );
    assert_eq!(related(&world.app).await, research);
    world.app.stop().await;
}

#[tokio::test]
async fn a_copy_row_failure_commits_neither_a_version_nor_a_partial_provenance() {
    let world = world().await;
    let before = snapshot(&world.app).await;
    sqlx::raw_sql(
        "create function refuse_copy_row() returns trigger language plpgsql as $$ begin \
         if new.copied_from_strategy_id is not null then raise exception 'deliberate provenance failure'; \
         end if; return new; end $$; create trigger refuse_copy_row before insert on strategies \
         for each row execute function refuse_copy_row()",
    ).execute(&world.app.pool).await.unwrap();
    let failed = copy(&world.app, &world.alice.0, world.source, "bob", Some(1)).await;
    assert_eq!(code(&failed), (500, Some("internal")), "{}", failed.text);
    assert_eq!(snapshot(&world.app).await, before);
    assert_eq!(failed.body["error"]["message"], "internal error");
    assert!(!failed.text.contains("deliberate provenance failure"));
    sqlx::raw_sql("drop trigger refuse_copy_row on strategies; drop function refuse_copy_row()")
        .execute(&world.app.pool)
        .await
        .unwrap();
    let recovered = copy(&world.app, &world.alice.0, world.source, "bob", Some(1)).await;
    assert_eq!(recovered.status, 201, "{}", recovered.text);
    assert_eq!(recovered.body["version"], json!(1));
    world.app.stop().await;
}
