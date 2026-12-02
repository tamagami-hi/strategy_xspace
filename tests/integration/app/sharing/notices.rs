use super::support::{admin_stop, copy_id, give, kinds, ms, notices, party, share, stop};
use crate::isolation::{insert_run, world};
use serde_json::{Value, json};
use time::Duration;

fn subject(kind: &str, id: impl ToString, name: &str) -> Value {
    json!({"kind": kind, "id": id.to_string(), "name": name})
}

#[tokio::test]
async fn a_share_tells_its_receiver_once_and_sharing_again_tells_no_one() {
    let world = world().await;
    let app = &world.app;
    let shared_ts = app
        .call(
            reqwest::Method::GET,
            &format!("/api/v1/runs/{}/shares", world.run),
            &world.alice.0,
            None,
        )
        .await
        .body["items"][0]["created_ts"]
        .clone();
    let reply = notices(app, &world.grace.0, "").await;
    assert_eq!(reply.body["unread_count"], 1);
    assert_eq!(reply.body["total"], 1);
    assert_eq!(reply.body["next_cursor"], Value::Null);
    let item = &reply.body["items"][0];
    assert!(item["id"].as_str().unwrap().parse::<uuid::Uuid>().is_ok());
    assert_eq!(item["kind"], "run_shared");
    assert_eq!(item["actor"], party(world.alice.1.id, "alice"));
    assert_eq!(item["owner"], json!({"username": "alice"}));
    assert_eq!(item["receiver"], json!({"username": "grace"}));
    assert_eq!(item["subject"], subject("run", world.run, "October"));
    assert_eq!(item["created_ts"], shared_ts);
    assert_eq!(item["read_ts"], Value::Null);
    let again = share(app, &world.alice.0, world.run, "grace").await;
    assert_eq!(again.status, 200, "{}", again.text);
    assert_eq!(notices(app, &world.grace.0, "").await.body["total"], 1);
    for other in [&world.alice.0, &world.bob.0, &world.admin.0] {
        let reply = notices(app, other, "").await;
        assert_eq!(reply.body["items"], json!([]));
        assert_eq!(reply.body["unread_count"], 0);
    }
    world.app.stop().await;
}

#[tokio::test]
async fn a_copy_tells_its_receiver_naming_the_copy_and_a_copy_to_oneself_tells_no_one() {
    let world = world().await;
    let app = &world.app;
    let copy = copy_id(&give(app, &world.alice.0, world.strategy, "bob").await);
    let given_ts = ms(&world);
    let reply = notices(app, &world.bob.0, "").await;
    assert_eq!(kinds(&reply), ["strategy_copied"]);
    let item = &reply.body["items"][0];
    assert_eq!(item["actor"], party(world.alice.1.id, "alice"));
    assert_eq!(item["owner"], json!({"username": "alice"}));
    assert_eq!(item["receiver"], json!({"username": "bob"}));
    assert_eq!(item["subject"], subject("strategy", copy, "straddle"));
    assert_eq!(item["created_ts"], given_ts);
    copy_id(&give(app, &world.alice.0, world.strategy, "alice").await);
    assert_eq!(
        notices(app, &world.alice.0, "").await.body["items"],
        json!([])
    );
    assert_eq!(notices(app, &world.bob.0, "").await.body["total"], 1);
    world.app.stop().await;
}

#[tokio::test]
async fn an_owners_stop_tells_the_receiver_and_the_admins_tells_owner_and_receiver() {
    let world = world().await;
    let app = &world.app;
    let grace = world.grace.1.id;
    let stopped = stop(app, &world.alice.0, world.run, grace).await;
    assert_eq!(stopped.status, 204, "{}", stopped.text);
    let reply = notices(app, &world.grace.0, "").await;
    assert_eq!(kinds(&reply), ["share_stopped", "run_shared"]);
    let item = &reply.body["items"][0];
    assert_eq!(item["actor"], party(world.alice.1.id, "alice"));
    assert_eq!(item["owner"], json!({"username": "alice"}));
    assert_eq!(item["receiver"], json!({"username": "grace"}));
    assert_eq!(item["subject"], subject("run", world.run, "October"));
    assert_eq!(item["created_ts"], ms(&world));
    assert_eq!(
        notices(app, &world.alice.0, "").await.body["items"],
        json!([])
    );
    assert_eq!(
        share(app, &world.alice.0, world.run, "grace").await.status,
        201
    );
    let stopped = admin_stop(app, &world.admin.0, world.run, grace).await;
    assert_eq!(stopped.status, 204, "{}", stopped.text);
    let admin = party(world.admin.1.id, "admin");
    for (auth, count) in [(&world.grace.0, 4), (&world.alice.0, 1)] {
        let reply = notices(app, auth, "").await;
        assert_eq!(reply.body["total"], count);
        let item = &reply.body["items"][0];
        assert_eq!(item["kind"], "share_stopped");
        assert_eq!(item["actor"], admin);
        assert_eq!(item["owner"], json!({"username": "alice"}));
        assert_eq!(item["receiver"], json!({"username": "grace"}));
        assert_eq!(item["subject"], subject("run", world.run, "October"));
    }
    assert_eq!(
        notices(app, &world.admin.0, "").await.body["items"],
        json!([])
    );
    world.app.stop().await;
}

#[tokio::test]
async fn a_reader_marks_only_their_own_notices_read_and_the_count_follows() {
    let world = world().await;
    let app = &world.app;
    copy_id(&give(app, &world.alice.0, world.strategy, "grace").await);
    let listed = notices(app, &world.grace.0, "").await;
    assert_eq!(listed.body["unread_count"], 2);
    let newest = listed.body["items"][0]["id"].as_str().unwrap().to_string();
    let oldest = listed.body["items"][1]["id"].as_str().unwrap().to_string();
    let mark = |id: &str| format!("/api/v1/notifications/{id}/read");
    let post = reqwest::Method::POST;
    let foreign = app
        .call(post.clone(), &mark(&oldest), &world.bob.0, None)
        .await;
    assert_eq!(foreign.status, 404, "{}", foreign.text);
    assert_eq!(foreign.body["error"]["code"], "not_found");
    assert_eq!(
        notices(app, &world.grace.0, "").await.body["unread_count"],
        2
    );
    app.clock.advance(Duration::seconds(7));
    let read_ts = ms(&world);
    let marked = app
        .call(post.clone(), &mark(&oldest), &world.grace.0, None)
        .await;
    assert_eq!(marked.status, 204, "{}", marked.text);
    app.clock.advance(Duration::seconds(7));
    let twice = app
        .call(post.clone(), &mark(&oldest), &world.grace.0, None)
        .await;
    assert_eq!(twice.status, 204, "{}", twice.text);
    let after = notices(app, &world.grace.0, "").await;
    assert_eq!(after.body["unread_count"], 1);
    assert_eq!(after.body["items"][1]["read_ts"], read_ts);
    assert_eq!(after.body["items"][0]["read_ts"], Value::Null);
    let unread = notices(app, &world.grace.0, "?unread=true").await;
    assert_eq!(unread.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(unread.body["items"][0]["id"], newest.as_str());
    assert_eq!(unread.body["total"], 1);
    for path in [mark(&uuid::Uuid::now_v7().to_string()), mark("not-a-uuid")] {
        let reply = app.call(post.clone(), &path, &world.grace.0, None).await;
        assert_eq!(reply.status, 404, "{path}: {}", reply.text);
    }
    let all = "/api/v1/notifications/read_all";
    assert_eq!(
        app.call(post.clone(), all, &world.bob.0, None).await.status,
        204
    );
    assert_eq!(
        notices(app, &world.grace.0, "").await.body["unread_count"],
        1
    );
    assert_eq!(
        app.call(post.clone(), all, &world.grace.0, None)
            .await
            .status,
        204
    );
    let done = notices(app, &world.grace.0, "?unread=true").await;
    assert_eq!(done.body["items"], json!([]));
    assert_eq!(done.body["unread_count"], 0);
    let everything = notices(app, &world.grace.0, "?unread=false").await;
    assert_eq!(everything.body["total"], 2);
    assert_eq!(everything.body["items"][1]["read_ts"], read_ts);
    let garbled = app
        .call(
            reqwest::Method::GET,
            "/api/v1/notifications?unread=maybe",
            &world.grace.0,
            None,
        )
        .await;
    assert_eq!(garbled.status, 400, "{}", garbled.text);
    world.app.stop().await;
}

#[tokio::test]
async fn notices_page_newest_first_by_their_cursor() {
    let world = world().await;
    let app = &world.app;
    for name in ["first", "second", "third"] {
        let run = insert_run(app, world.alice.1.id, world.strategy, name).await;
        assert_eq!(share(app, &world.alice.0, run, "grace").await.status, 201);
    }
    let first = notices(app, &world.grace.0, "?limit=3").await;
    assert_eq!(first.body["total"], 4);
    assert_eq!(first.body["unread_count"], 4);
    let names: Vec<&str> = first.body["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["subject"]["name"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["third", "second", "first"]);
    let cursor = first.body["next_cursor"].as_str().unwrap();
    let rest = notices(app, &world.grace.0, &format!("?limit=3&cursor={cursor}")).await;
    assert_eq!(rest.body["items"][0]["subject"]["name"], "October");
    assert_eq!(rest.body["items"].as_array().unwrap().len(), 1);
    assert_eq!(rest.body["next_cursor"], Value::Null);
    let refused = app
        .call(
            reqwest::Method::GET,
            "/api/v1/notifications?limit=0",
            &world.grace.0,
            None,
        )
        .await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    world.app.stop().await;
}

#[tokio::test]
async fn the_session_read_carries_the_callers_unread_count() {
    let world = world().await;
    let app = &world.app;
    let me = |auth| async move {
        let reply = app
            .call(reqwest::Method::GET, "/api/v1/auth/me", auth, None)
            .await;
        assert_eq!(reply.status, 200, "{}", reply.text);
        reply.body["unread_notifications"].clone()
    };
    assert_eq!(me(&world.grace.0).await, 1);
    assert_eq!(me(&world.alice.0).await, 0);
    copy_id(&give(app, &world.alice.0, world.strategy, "grace").await);
    assert_eq!(me(&world.grace.0).await, 2);
    let all = "/api/v1/notifications/read_all";
    let read = app
        .call(reqwest::Method::POST, all, &world.grace.0, None)
        .await;
    assert_eq!(read.status, 204, "{}", read.text);
    assert_eq!(me(&world.grace.0).await, 0);
    world.app.stop().await;
}
