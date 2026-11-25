use super::{REPLAYS, control, state_of};
use crate::app::{Auth, Reply, TestApp};
use crate::market_data::signed_in;
use reqwest::Method;
use serde_json::json;

const TRUSTED_DAY: &str = "2026-10-29";

async fn opened(app: &TestApp, auth: &Auth) -> String {
    let body = json!({"date": TRUSTED_DAY, "underlying": "NIFTY"});
    let reply = app.call(Method::POST, REPLAYS, auth, Some(body)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body["replay_id"].as_str().unwrap().to_string()
}

async fn chain(app: &TestApp, auth: &Auth, id: &str, query: &str) -> Reply {
    let path = format!("{REPLAYS}/{id}/chain{query}");
    app.call(Method::GET, &path, auth, None).await
}

async fn second_of(app: &TestApp, auth: &Auth, id: &str) -> u64 {
    let state = state_of(app, auth, id).await;
    assert_eq!(state.status, 200, "{}", state.text);
    state.body["ts"].as_u64().expect(&state.text)
}

#[tokio::test]
async fn a_replay_reads_the_chain_the_market_route_gives_at_its_second() {
    let (app, auth) = signed_in().await;
    let id = opened(&app, &auth).await;
    let stepped = control(&app, &auth, &id, json!({"action": "step", "seconds": 60})).await;
    assert_eq!(stepped.status, 200, "{}", stepped.text);
    let ts = second_of(&app, &auth, &id).await;
    let reply = chain(&app, &auth, &id, &format!("?ts={ts}")).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let by = ts + 999;
    let market = format!("/api/v1/market/chain?underlying=NIFTY&ts={by}");
    let same = app.call(Method::GET, &market, &auth, None).await;
    assert_eq!(same.status, 200, "{}", same.text);
    assert_eq!(reply.body, same.body);
    assert!(
        !reply.body["strikes"].as_array().unwrap().is_empty(),
        "{}",
        reply.text
    );
    app.stop().await;
}

#[tokio::test]
async fn the_chain_is_the_frame_of_the_second_asked_the_days_first_one_too() {
    let (app, auth) = signed_in().await;
    let id = opened(&app, &auth).await;
    for _ in 0..2 {
        let ts = second_of(&app, &auth, &id).await;
        let reply = chain(&app, &auth, &id, &format!("?ts={ts}")).await;
        assert_eq!(reply.status, 200, "{}", reply.text);
        let frame = reply.body["ts"].as_u64().unwrap();
        assert!((ts..ts + 1_000).contains(&frame), "{ts}: {frame}");
        control(&app, &auth, &id, json!({"action": "step", "seconds": 1})).await;
    }
    app.stop().await;
}

#[tokio::test]
async fn a_second_the_replay_has_not_reached_is_refused() {
    let (app, auth) = signed_in().await;
    let id = opened(&app, &auth).await;
    let ts = second_of(&app, &auth, &id).await;
    let ahead = chain(&app, &auth, &id, &format!("?ts={}", ts + 1_000)).await;
    assert_eq!(ahead.status, 400, "{}", ahead.text);
    assert_eq!(
        ahead.body["error"]["details"][0]["path"], "ts",
        "{}",
        ahead.text
    );
    app.stop().await;
}

#[tokio::test]
async fn a_second_before_the_replays_day_or_no_second_is_refused() {
    let (app, auth) = signed_in().await;
    let id = opened(&app, &auth).await;
    let ts = second_of(&app, &auth, &id).await;
    let day_before = chain(&app, &auth, &id, &format!("?ts={}", ts - 86_400_000)).await;
    assert_eq!(day_before.status, 400, "{}", day_before.text);
    let none = chain(&app, &auth, &id, "").await;
    assert_eq!(none.status, 400, "{}", none.text);
    app.stop().await;
}

#[tokio::test]
async fn another_users_replay_has_no_chain_and_a_closed_one_is_gone() {
    let (app, auth) = signed_in().await;
    let id = opened(&app, &auth).await;
    let ts = second_of(&app, &auth, &id).await;
    let admin = app.admin().await;
    let other = app.user(&admin, "other").await;
    let refused = chain(&app, &other, &id, &format!("?ts={ts}")).await;
    assert_eq!(refused.status, 404, "{}", refused.text);
    let path = format!("{REPLAYS}/{id}");
    let closed = app.call(Method::DELETE, &path, &auth, None).await;
    assert_eq!(closed.status, 204, "{}", closed.text);
    let gone = chain(&app, &auth, &id, &format!("?ts={ts}")).await;
    assert_eq!(gone.status, 404, "{}", gone.text);
    app.stop().await;
}
