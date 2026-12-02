use super::support::{ADMIN_SHARES, admin_stop, copy_id, get, give, share};
use crate::isolation::{World, caller_of, insert_run, insert_strategy, world};
use reqwest::Method;
use serde_json::json;
use uuid::Uuid;

fn pairs(reply: &crate::app::Reply) -> Vec<(String, String, String)> {
    reply.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| {
            let text = |key: &str| item[key]["username"].as_str().unwrap().to_string();
            (
                item["kind"].as_str().unwrap().to_string(),
                text("owner"),
                text("receiver"),
            )
        })
        .collect()
}

fn row(kind: &str, owner: &str, receiver: &str) -> (String, String, String) {
    (kind.to_string(), owner.to_string(), receiver.to_string())
}

async fn bobs_run_shared_with_grace(world: &World) -> Uuid {
    let bob = caller_of(&world.app, "bob").await;
    let strategy = insert_strategy(&world.app, bob.id, "strangle").await;
    let run = insert_run(&world.app, bob.id, strategy, "November").await;
    assert_eq!(
        share(&world.app, &world.bob.0, run, "grace").await.status,
        201
    );
    run
}

#[tokio::test]
async fn the_admin_lists_every_share_and_copy_filtered_by_user() {
    let world = world().await;
    let app = &world.app;
    let bobs = bobs_run_shared_with_grace(&world).await;
    copy_id(&give(app, &world.alice.0, world.strategy, "bob").await);
    let all = get(app, &world.admin.0, ADMIN_SHARES).await;
    assert_eq!(all.status, 200, "{}", all.text);
    assert_eq!(
        pairs(&all),
        [
            row("copy", "alice", "bob"),
            row("run", "bob", "grace"),
            row("run", "alice", "grace")
        ]
    );
    assert_eq!(
        all.body["items"][1]["subject"],
        json!({"id": bobs, "name": "November"})
    );
    let by = |id: Uuid| format!("{ADMIN_SHARES}?user={id}");
    let grace = get(app, &world.admin.0, &by(world.grace.1.id)).await;
    assert_eq!(
        pairs(&grace),
        [row("run", "bob", "grace"), row("run", "alice", "grace")]
    );
    let alice = get(app, &world.admin.0, &by(world.alice.1.id)).await;
    assert_eq!(
        pairs(&alice),
        [row("copy", "alice", "bob"), row("run", "alice", "grace")]
    );
    let nobody = get(app, &world.admin.0, &by(Uuid::now_v7())).await;
    assert_eq!(nobody.body["items"], json!([]));
    let garbled = get(app, &world.admin.0, &format!("{ADMIN_SHARES}?user=grace")).await;
    assert_eq!(garbled.status, 400, "{}", garbled.text);
    for other in [&world.alice.0, &world.bob.0, &world.grace.0] {
        let reply = get(app, other, ADMIN_SHARES).await;
        assert_eq!(reply.status, 403, "{}", reply.text);
        assert_eq!(reply.body["error"]["code"], "forbidden");
    }
    world.app.stop().await;
}

#[tokio::test]
async fn the_admin_stops_any_runs_share_and_no_one_else_may() {
    let world = world().await;
    let app = &world.app;
    let bobs = bobs_run_shared_with_grace(&world).await;
    let grace = world.grace.1.id;
    for other in [&world.alice.0, &world.bob.0, &world.grace.0] {
        let reply = admin_stop(app, other, bobs, grace).await;
        assert_eq!(reply.status, 403, "{}", reply.text);
    }
    let run_path = format!("/api/v1/runs/{bobs}");
    assert_eq!(get(app, &world.grace.0, &run_path).await.status, 200);
    let stopped = admin_stop(app, &world.admin.0, bobs, grace).await;
    assert_eq!(stopped.status, 204, "{}", stopped.text);
    assert_eq!(get(app, &world.grace.0, &run_path).await.status, 404);
    let again = admin_stop(app, &world.admin.0, bobs, grace).await;
    assert_eq!(again.status, 404, "{}", again.text);
    let unshared = admin_stop(app, &world.admin.0, world.run, world.bob.1.id).await;
    assert_eq!(unshared.status, 404, "{}", unshared.text);
    let garbled = app
        .call(
            Method::DELETE,
            &format!("{ADMIN_SHARES}/{bobs}/grace"),
            &world.admin.0,
            None,
        )
        .await;
    assert_eq!(garbled.status, 404, "{}", garbled.text);
    let left = get(app, &world.admin.0, ADMIN_SHARES).await;
    assert_eq!(pairs(&left), [row("run", "alice", "grace")]);
    world.app.stop().await;
}
