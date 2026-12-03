use super::{REPLAYS, control, registered};
use crate::app::TestApp;
use crate::runs::strategy_of;
use crate::store_jobs::settled;
use crate::sweeps::archive;
use reqwest::Method;
use serde_json::json;
use time::Duration;
use time::macros::datetime;

#[tokio::test]
async fn with_the_hold_on_once_the_market_opens_a_strategy_neither_plays_nor_seeks_nor_steps() {
    let root = archive();
    let before_the_open = datetime!(2026-11-02 09:05:00 +05:30);
    let app = TestApp::start_held(before_the_open, &[("SSP_ARCHIVE_DIR", Some(&root))]).await;
    settled(&app).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let strategy = strategy_of(&app, &ann, "watched", "NIFTY").await;
    let body = json!({
        "date": "2026-10-26", "underlying": "NIFTY",
        "strategy": {
            "strategy_id": strategy, "strategy_version": 1,
            "fill_model": "next_touch", "capital_paise": null,
        },
    });
    let reply = app.call(Method::POST, REPLAYS, &ann, Some(body)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap();
    let first = reply.body["grid"]["first_ts"].as_u64().unwrap();
    app.clock.advance(Duration::minutes(15));
    for action in [
        json!({"action": "seek", "ts": first + 60_000}),
        json!({"action": "seek", "ts": first}),
        json!({"action": "step", "seconds": 1}),
        json!({"action": "play"}),
    ] {
        let refused = control(&app, &ann, id, action.clone()).await;
        assert_eq!(refused.status, 409, "{action}: {}", refused.text);
        assert_eq!(
            refused.body["error"]["code"], "market_open",
            "{}",
            refused.text
        );
    }
    let paused = control(&app, &ann, id, json!({"action": "pause"})).await;
    assert_eq!(paused.status, 200, "{}", paused.text);
    let speed = json!({"action": "speed", "speed": 2});
    assert_eq!(control(&app, &ann, id, speed).await.status, 200);
    app.stop().await;
}

#[tokio::test]
async fn a_replay_with_no_strategy_seeks_while_the_market_is_open() {
    let root = archive();
    let in_the_session = datetime!(2026-11-02 10:00:00 +05:30);
    let app = TestApp::start_at(in_the_session, &[("SSP_ARCHIVE_DIR", Some(&root))]).await;
    registered(&app).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let body = json!({"date": "2026-10-26", "underlying": "NIFTY"});
    let reply = app.call(Method::POST, REPLAYS, &ann, Some(body)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap();
    let first = reply.body["grid"]["first_ts"].as_u64().unwrap();
    let seek = json!({"action": "seek", "ts": first + 60_000});
    assert_eq!(control(&app, &ann, id, seek).await.status, 200);
    app.stop().await;
}
