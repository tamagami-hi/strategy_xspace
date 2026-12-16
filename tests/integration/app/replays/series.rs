use super::REPLAYS;
use crate::app::{Auth, Reply, TestApp};
use crate::market_data::signed_in;
use reqwest::Method;
use serde_json::{Value, json};

const TRUSTED_DAY: &str = "2026-10-29";

async fn opened(app: &TestApp, auth: &Auth) -> Value {
    let body = json!({"date": TRUSTED_DAY, "underlying": "NIFTY"});
    let reply = app.call(Method::POST, REPLAYS, auth, Some(body)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body
}

async fn series(app: &TestApp, auth: &Auth, id: &str, query: &str) -> Reply {
    let path = format!("{REPLAYS}/{id}/series?{query}");
    app.call(Method::GET, &path, auth, None).await
}

#[tokio::test]
async fn a_strikes_series_is_the_market_routes_for_the_same_security() {
    let (app, auth) = signed_in().await;
    let replay = opened(&app, &auth).await;
    let id = replay["replay_id"].as_str().unwrap();
    assert_eq!(replay["chain"]["expiry"], "2026-11-03");
    let strikes = replay["chain"]["strikes"].as_array().unwrap();
    let strike = strikes[strikes.len() / 2].as_i64().unwrap();
    let first = replay["grid"]["first_ts"].as_u64().unwrap();
    let by = first + 999;
    let chain = format!("/api/v1/market/chain?underlying=NIFTY&ts={by}");
    let chain = app.call(Method::GET, &chain, &auth, None).await.body;
    let row = chain["strikes"].as_array().unwrap().iter();
    let row = row
        .clone()
        .find(|row| row["strike_paise"] == strike)
        .unwrap();
    for (of, side) in [("ce", "ce"), ("pe", "pe")] {
        let reply = series(&app, &auth, id, &format!("of={of}&strike_paise={strike}")).await;
        assert_eq!(reply.status, 200, "{}", reply.text);
        let security = row[side]["key"].as_str().unwrap();
        assert_eq!(reply.body["key"], security, "{of}");
        let market = format!("/api/v1/market/series?key={security}&date={TRUSTED_DAY}&fields=ltp");
        let market = app.call(Method::GET, &market, &auth, None).await;
        assert_eq!(market.status, 200, "{}", market.text);
        let rows = market.body["rows"].as_array().unwrap();
        let expected: Vec<&Value> = rows.iter().map(|row| &row["ltp"]).collect();
        let found: Vec<&Value> = reply.body["value"].as_array().unwrap().iter().collect();
        assert_eq!(found, expected, "{of}");
        let from = reply.body["from_ts"].as_u64().unwrap();
        let after = reply.body["after"].as_array().unwrap();
        for (after, row) in after.iter().zip(rows) {
            let second = row["ts"].as_u64().unwrap() / 1_000;
            assert_eq!(second * 1_000, from + after.as_u64().unwrap() * 1_000);
        }
    }
    app.stop().await;
}

#[tokio::test]
async fn a_chart_the_day_does_not_hold_is_refused_by_its_field() {
    let (app, auth) = signed_in().await;
    let replay = opened(&app, &auth).await;
    let id = replay["replay_id"].as_str().unwrap();
    for (query, path) in [
        ("of=strangle", "of"),
        ("of=ce", "strike_paise"),
        ("of=straddle&strike_paise=1", "strike_paise"),
    ] {
        let reply = series(&app, &auth, id, query).await;
        assert_eq!(reply.status, 400, "{query}: {}", reply.text);
        assert_eq!(reply.body["error"]["details"][0]["path"], path, "{query}");
    }
    app.stop().await;
}

#[tokio::test]
async fn another_users_replay_has_no_series() {
    let (app, auth) = signed_in().await;
    let replay = opened(&app, &auth).await;
    let id = replay["replay_id"].as_str().unwrap();
    let admin = app.admin().await;
    let reply = series(&app, &admin, id, "of=spot").await;
    assert_eq!(reply.status, 404, "{}", reply.text);
    let own = series(&app, &auth, id, "of=spot").await;
    assert_eq!(own.status, 200, "{}", own.text);
    app.stop().await;
}
