use super::support::{GIVEN, copy_id, get, give, ms, party, share};
use crate::isolation::world;
use reqwest::Method;
use serde_json::{Value, json};

#[tokio::test]
async fn the_given_list_holds_the_callers_run_shares_and_copies_newest_first() {
    let world = world().await;
    let app = &world.app;
    let alice = party(world.alice.1.id, "alice");
    let shared_ts = get(
        app,
        &world.alice.0,
        &format!("/api/v1/runs/{}/shares", world.run),
    )
    .await
    .body["items"][0]["created_ts"]
        .clone();
    let copy = copy_id(&give(app, &world.alice.0, world.strategy, "bob").await);
    let copied_ts = ms(&world);
    assert_eq!(
        share(app, &world.alice.0, world.run, "bob").await.status,
        201
    );
    let to_bob_ts = ms(&world);
    copy_id(&give(app, &world.alice.0, world.strategy, "alice").await);
    let reply = get(app, &world.alice.0, GIVEN).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let run = json!({"id": world.run, "name": "October"});
    assert_eq!(
        reply.body["items"],
        json!([
            {"kind": "run", "subject": run, "source": null, "owner": alice,
             "receiver": party(world.bob.1.id, "bob"), "created_ts": to_bob_ts},
            {"kind": "copy", "subject": {"id": copy, "name": "straddle"},
             "source": {"id": world.strategy, "name": "straddle", "version": 1},
             "owner": alice, "receiver": party(world.bob.1.id, "bob"), "created_ts": copied_ts},
            {"kind": "run", "subject": run, "source": null, "owner": alice,
             "receiver": party(world.grace.1.id, "grace"), "created_ts": shared_ts},
        ])
    );
    for other in [&world.bob.0, &world.grace.0, &world.admin.0] {
        let reply = get(app, other, GIVEN).await;
        assert_eq!(reply.status, 200, "{}", reply.text);
        assert_eq!(reply.body["items"], json!([]));
    }
    let removed = app
        .call(
            Method::DELETE,
            &format!("/api/v1/strategies/{copy}"),
            &world.bob.0,
            None,
        )
        .await;
    assert_eq!(removed.status, 204, "{}", removed.text);
    let after = get(app, &world.alice.0, GIVEN).await;
    let kinds: Vec<&Value> = after.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| &item["kind"])
        .collect();
    assert_eq!(kinds, [&json!("run"), &json!("run")]);
    world.app.stop().await;
}
