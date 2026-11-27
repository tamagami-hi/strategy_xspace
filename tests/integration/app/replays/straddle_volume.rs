use super::REPLAYS;
use crate::app::{Auth, Reply, TestApp};
use crate::market_data::signed_in;
use reqwest::Method;
use serde_json::{Value, json};

const TRUSTED_DAY: &str = "2026-10-29";

async fn opened(app: &TestApp, auth: &Auth) -> (String, Value) {
    let body = json!({"date": TRUSTED_DAY, "underlying": "NIFTY"});
    let reply = app.call(Method::POST, REPLAYS, auth, Some(body)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    (id, reply.body)
}

async fn series(app: &TestApp, auth: &Auth, id: &str, query: &str) -> Reply {
    let path = format!("{REPLAYS}/{id}/series?{query}");
    app.call(Method::GET, &path, auth, None).await
}

async fn chain_by(app: &TestApp, auth: &Auth, ts: u64) -> Value {
    let path = format!("/api/v1/market/chain?underlying=NIFTY&ts={}", ts + 999);
    let reply = app.call(Method::GET, &path, auth, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body
}

fn pair(chain: &Value, strike: i64) -> Value {
    let rows = chain["strikes"].as_array().unwrap();
    let row = rows
        .iter()
        .find(|row| row["strike_paise"] == strike)
        .unwrap();
    match (row["ce"]["volume"].as_u64(), row["pe"]["volume"].as_u64()) {
        (Some(call), Some(put)) => json!(call + put),
        _ => Value::Null,
    }
}

fn seconds(reply: &Reply) -> Vec<(usize, u64)> {
    let from = reply.body["from_ts"].as_u64().unwrap();
    let after = reply.body["after"].as_array().unwrap();
    let last = after.len() - 1;
    [0, last / 2, last]
        .into_iter()
        .map(|at| (at, from + after[at].as_u64().unwrap() * 1_000))
        .collect()
}

#[tokio::test]
async fn a_straddles_volume_is_the_chain_routes_ce_and_pe_volume_at_each_second() {
    let (app, auth) = signed_in().await;
    let (id, replay) = opened(&app, &auth).await;
    let strikes = replay["chain"]["strikes"].as_array().unwrap();
    let strike = strikes[strikes.len() / 2].as_i64().unwrap();
    let reply = series(
        &app,
        &auth,
        &id,
        &format!("of=straddle_volume&strike_paise={strike}"),
    )
    .await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let values = reply.body["value"].as_array().unwrap();
    for (at, ts) in seconds(&reply) {
        let chain = chain_by(&app, &auth, ts).await;
        assert_eq!(
            values[at],
            pair(&chain, strike),
            "the straddle's volume at {ts}"
        );
    }
    app.stop().await;
}

#[tokio::test]
async fn the_atm_straddles_volume_names_the_atm_straddles_strike_each_second() {
    let (app, auth) = signed_in().await;
    let (id, _) = opened(&app, &auth).await;
    let volume = series(&app, &auth, &id, "of=atm_straddle_volume").await;
    assert_eq!(volume.status, 200, "{}", volume.text);
    let price = series(&app, &auth, &id, "of=atm_straddle").await;
    assert_eq!(volume.body["strike"], price.body["strike"]);
    assert_eq!(volume.body["after"], price.body["after"]);
    let values = volume.body["value"].as_array().unwrap();
    let named = volume.body["strike"].as_array().unwrap();
    for (at, ts) in seconds(&volume) {
        let chain = chain_by(&app, &auth, ts).await;
        let strike = named[at].as_i64().unwrap();
        assert_eq!(
            values[at],
            pair(&chain, strike),
            "the ATM straddle's volume at {ts}"
        );
    }
    app.stop().await;
}

#[tokio::test]
async fn a_straddles_volume_asks_for_a_strike_of_the_day() {
    let (app, auth) = signed_in().await;
    let (id, _) = opened(&app, &auth).await;
    for query in ["of=straddle_volume", "of=straddle_volume&strike_paise=1"] {
        let reply = series(&app, &auth, &id, query).await;
        assert_eq!(reply.status, 400, "{query}: {}", reply.text);
        assert_eq!(
            reply.body["error"]["details"][0]["path"], "strike_paise",
            "{query}"
        );
    }
    app.stop().await;
}
