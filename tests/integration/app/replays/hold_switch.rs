use super::attached::{attached_on, post, wait_for};
use super::{control, listen, run_clock, until_state};
use crate::app::Reply;
use crate::limits::support::{Ready, ready};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::clock::Clock;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};

const DAY: &str = "2026-10-26";
const MONDAY_11: OffsetDateTime = datetime!(2026-11-02 11:00:00 +05:30);
const MONDAY_BEFORE_THE_OPEN: OffsetDateTime = datetime!(2026-11-02 09:14:50 +05:30);
const HOLD: &str = "/api/v1/admin/settings/market_hours_hold";
const PLAYED_PAST_THE_OPEN_MS: u64 = 15_000;

fn moved_to(ready: &Ready, at: OffsetDateTime) {
    let app = &ready.work.app;
    app.clock.advance(at - app.clock.now());
}

async fn attach(ready: &Ready) -> Reply {
    let work = &ready.work;
    post(&work.app, &work.owner, attached_on(work.strategy, DAY)).await
}

async fn opened(ready: &Ready) -> (String, u64) {
    let reply = attach(ready).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    (id, reply.body["grid"]["first_ts"].as_u64().unwrap())
}

async fn switch(ready: &Ready, on: bool) {
    let work = &ready.work;
    let body = Some(json!({"value": on}));
    let reply = work.app.call(Method::PUT, HOLD, &work.admin, body).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
}

async fn answered(ready: &Ready, id: &str, action: Value) -> Reply {
    control(&ready.work.app, &ready.work.owner, id, action).await
}

#[tokio::test]
async fn with_the_hold_off_a_strategy_is_attached_and_driven_inside_the_session() {
    let ready = ready().await;
    moved_to(&ready, MONDAY_11);
    let (id, first) = opened(&ready).await;
    for action in [
        json!({"action": "seek", "ts": first + 60_000}),
        json!({"action": "step", "seconds": 1}),
        json!({"action": "play"}),
    ] {
        let reply = answered(&ready, &id, action.clone()).await;
        assert_eq!(reply.status, 200, "{action}: {}", reply.text);
    }
    ready.work.app.stop().await;
}

#[tokio::test]
async fn with_the_hold_off_a_replay_playing_at_the_open_plays_on() {
    let ready = ready().await;
    let work = &ready.work;
    moved_to(&ready, MONDAY_BEFORE_THE_OPEN);
    let (id, first) = opened(&ready).await;
    let heard = listen(&work.app, &work.owner, &id).await;
    let played = answered(&ready, &id, json!({"action": "play"})).await;
    assert_eq!(played.status, 200, "{}", played.text);
    run_clock(&work.app, 20, Duration::seconds(1)).await;
    let past_the_open = first + PLAYED_PAST_THE_OPEN_MS;
    until_state(&heard, |state| state["ts"].as_u64() >= Some(past_the_open)).await;
    assert_eq!(heard.named("error"), Vec::<Value>::new());
    let seek = json!({"action": "seek", "ts": first});
    let sought = answered(&ready, &id, seek).await;
    assert_eq!(sought.status, 200, "{}", sought.text);
    heard.hang_up();
    ready.work.app.stop().await;
}

#[tokio::test]
async fn turning_the_hold_on_stops_a_playing_replay_and_turning_it_off_lets_one_attach() {
    let ready = ready().await;
    let work = &ready.work;
    moved_to(&ready, MONDAY_11);
    let (id, _) = opened(&ready).await;
    let heard = listen(&work.app, &work.owner, &id).await;
    let played = answered(&ready, &id, json!({"action": "play"})).await;
    assert_eq!(played.status, 200, "{}", played.text);
    switch(&ready, true).await;
    run_clock(&work.app, 4, Duration::seconds(1)).await;
    let error = wait_for(&heard, "error").await;
    assert_eq!(error["error"]["code"], "market_open", "{error}");
    let refused = attach(&ready).await;
    assert_eq!(refused.status, 409, "{}", refused.text);
    assert_eq!(refused.body["error"]["code"], "market_open");
    switch(&ready, false).await;
    let again = attach(&ready).await;
    assert_eq!(again.status, 201, "{}", again.text);
    heard.hang_up();
    ready.work.app.stop().await;
}
