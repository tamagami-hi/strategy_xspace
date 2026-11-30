use crate::market_data::{get, signed_in};
use serde_json::Value;

const DAY: &str = "2026-10-29";

async fn spot(app: &crate::app::TestApp, auth: &crate::app::Auth) -> u64 {
    let listed = get(app, auth, "/instruments?q=NIFTY&kind=IDX&limit=20").await;
    let items = listed.body["items"].as_array().unwrap();
    let found = items
        .iter()
        .find(|item| item["underlying"] == "NIFTY")
        .unwrap();
    found["security_id"].as_u64().unwrap()
}

#[tokio::test]
async fn the_chain_at_a_date_and_time_holds_each_side_with_its_id() {
    let (app, ann) = signed_in().await;
    let days = get(&app, &ann, "/days?source=index:NIFTY").await;
    assert_eq!(days.status, 200, "{}", days.text);
    let path = format!("/chain?underlying=NIFTY&date={DAY}&time=15:29:00");
    let reply = get(&app, &ann, &path).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert!(reply.body["spot_paise"].is_i64(), "{}", reply.text);
    assert!(reply.body["risk_free_rate_ppb"].is_null());
    let strikes = reply.body["strikes"].as_array().unwrap();
    assert!(!strikes.is_empty());
    let side = &strikes[0]["ce"];
    assert!(side["security_id"].is_u64(), "{side}");
    assert!(
        side.get("ltp_paise").is_some() && side.get("oi").is_some(),
        "{side}"
    );
    assert!(
        side.get("iv").is_some() && side.get("delta").is_some(),
        "{side}"
    );
    assert_eq!(side["greeks_unknown"], "no_risk_free_rate", "{side}");
    app.stop().await;
}

#[tokio::test]
async fn a_chain_with_no_time_or_a_bad_underlying_is_refused() {
    let (app, ann) = signed_in().await;
    assert_eq!(get(&app, &ann, "/chain?underlying=NIFTY").await.status, 400);
    let path = format!("/chain?underlying=nope&date={DAY}&time=10:00:00");
    assert_eq!(get(&app, &ann, &path).await.status, 404);
    app.stop().await;
}

#[tokio::test]
async fn a_series_answers_one_day_of_its_fields_and_its_gaps() {
    let (app, ann) = signed_in().await;
    let id = spot(&app, &ann).await;
    let path = format!("/series?security_id={id}&date={DAY}&fields=spot_price");
    let reply = get(&app, &ann, &path).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let rows = reply.body["rows"].as_array().unwrap();
    assert!(!rows.is_empty());
    assert!(
        rows[0]["ts"].is_u64() && rows[0]["spot_price"].is_i64(),
        "{}",
        rows[0]
    );
    assert!(reply.body["gaps"].is_array());
    app.stop().await;
}

#[tokio::test]
async fn a_series_of_a_field_its_instrument_lacks_is_refused() {
    let (app, ann) = signed_in().await;
    let id = spot(&app, &ann).await;
    let path = format!("/series?security_id={id}&date={DAY}&fields=nothing");
    let refused = get(&app, &ann, &path).await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    assert_eq!(refused.body["error"]["code"], "unknown_field");
    app.stop().await;
}

#[tokio::test]
async fn derived_bars_open_on_their_start_and_candles_wait_on_tickvault() {
    let (app, ann) = signed_in().await;
    let id = spot(&app, &ann).await;
    let path = format!("/bars?security_id={id}&date={DAY}&timeframe=1m&source=derived");
    let reply = get(&app, &ann, &path).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    assert_eq!(reply.body["source"], "derived");
    let bars = reply.body["bars"].as_array().unwrap();
    assert!(!bars.is_empty(), "{}", reply.text);
    let bar: &Value = &bars[0];
    assert!(bar["ts"].is_u64() && bar["open_paise"].is_i64(), "{bar}");
    assert_eq!(bar["ts"].as_u64().unwrap() % 60_000, 0, "{bar}");
    let path = format!("/bars?security_id={id}&date={DAY}&timeframe=1m&source=candles");
    let refused = get(&app, &ann, &path).await;
    assert_eq!(refused.status, 422, "{}", refused.text);
    app.stop().await;
}
