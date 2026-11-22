use super::{REPLAYS, app_at, open};
use crate::app::{Auth, TestApp};
use reqwest::Method;
use time::macros::datetime;

const SATURDAY: time::OffsetDateTime = datetime!(2026-10-31 18:00:00 +05:30);

const SLOTS: [&str; 6] = ["ann", "bob", "cat", "dan", "eve", "fay"];

async fn users<const N: usize>(app: &TestApp, names: [&str; N]) -> [Auth; N] {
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
    let holders = users(&app, SLOTS).await;
    let [gus] = users(&app, ["gus"]).await;
    let mut held = Vec::new();
    for holder in &holders {
        let opened = open(&app, holder).await;
        assert_eq!(opened.status, 201, "{}", opened.text);
        held.push(opened);
    }
    let seventh = open(&app, &gus).await;
    assert_eq!(seventh.status, 409, "{}", seventh.text);
    assert_eq!(
        seventh.body["error"]["code"], "limit_reached",
        "{}",
        seventh.text
    );
    let id = held[1].body["replay_id"].as_str().unwrap();
    let path = format!("{REPLAYS}/{id}");
    let closed = app.call(Method::DELETE, &path, &holders[1], None).await;
    assert_eq!(closed.status, 204, "{}", closed.text);
    assert_eq!(open(&app, &gus).await.status, 201);
    app.stop().await;
}

#[tokio::test]
async fn a_users_own_next_replay_replaces_theirs_when_every_slot_is_taken() {
    let app = app_at(SATURDAY).await;
    let holders = users(&app, SLOTS).await;
    let ann = &holders[0];
    let first = open(&app, ann).await;
    for holder in &holders[1..] {
        assert_eq!(open(&app, holder).await.status, 201);
    }
    let again = open(&app, ann).await;
    assert_eq!(again.status, 201, "{}", again.text);
    assert_eq!(again.body["closed_replay_id"], first.body["replay_id"]);
    app.stop().await;
}

#[tokio::test]
async fn opens_at_the_same_moment_keep_one_replay_for_a_user() {
    let app = app_at(SATURDAY).await;
    let [ann] = users(&app, ["ann"]).await;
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
