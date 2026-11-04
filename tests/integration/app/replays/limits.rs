use super::{REPLAYS, app_at, open};
use crate::app::{Auth, TestApp};
use reqwest::Method;
use time::macros::datetime;

const SATURDAY: time::OffsetDateTime = datetime!(2026-10-31 18:00:00 +05:30);

async fn users(app: &TestApp, names: [&str; 3]) -> [Auth; 3] {
    let admin = app.admin().await;
    let mut made = Vec::new();
    for name in names {
        made.push(app.user(&admin, name).await);
    }
    made.try_into().ok().unwrap()
}

#[tokio::test]
async fn the_replays_open_stay_within_the_memory_set_aside_for_them() {
    let app = app_at(SATURDAY).await;
    let [ann, bob, cat] = users(&app, ["ann", "bob", "cat"]).await;
    assert_eq!(open(&app, &ann).await.status, 201);
    let second = open(&app, &bob).await;
    assert_eq!(second.status, 201, "{}", second.text);
    let third = open(&app, &cat).await;
    assert_eq!(third.status, 409, "{}", third.text);
    assert_eq!(
        third.body["error"]["code"], "limit_reached",
        "{}",
        third.text
    );
    let id = second.body["replay_id"].as_str().unwrap();
    let path = format!("{REPLAYS}/{id}");
    let closed = app.call(Method::DELETE, &path, &bob, None).await;
    assert_eq!(closed.status, 204, "{}", closed.text);
    assert_eq!(open(&app, &cat).await.status, 201);
    app.stop().await;
}

#[tokio::test]
async fn a_users_own_next_replay_replaces_theirs_when_every_slot_is_taken() {
    let app = app_at(SATURDAY).await;
    let [ann, bob, _] = users(&app, ["ann", "bob", "cat"]).await;
    let first = open(&app, &ann).await;
    assert_eq!(open(&app, &bob).await.status, 201);
    let again = open(&app, &ann).await;
    assert_eq!(again.status, 201, "{}", again.text);
    assert_eq!(again.body["closed_replay_id"], first.body["replay_id"]);
    app.stop().await;
}

#[tokio::test]
async fn opens_at_the_same_moment_keep_one_replay_for_a_user() {
    let app = app_at(SATURDAY).await;
    let [ann, _, _] = users(&app, ["ann", "bob", "cat"]).await;
    let (one, other) = tokio::join!(open(&app, &ann), open(&app, &ann));
    assert_eq!((one.status, other.status), (201, 201));
    let ids = [&one.body["replay_id"], &other.body["replay_id"]];
    let read = |id: &serde_json::Value| format!("{REPLAYS}/{}", id.as_str().unwrap());
    let (first, second) = (read(ids[0]), read(ids[1]));
    let (one, other) = tokio::join!(
        app.call(Method::GET, &first, &ann, None),
        app.call(Method::GET, &second, &ann, None)
    );
    let mut statuses = [one.status, other.status];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 404]);
    app.stop().await;
}
