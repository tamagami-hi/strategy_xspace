use super::book::{atm, clock, ltp, option, oracle, order, refusal};
use super::{app_at, control, opened};
use crate::app::START;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::Side;

const EXPIRY: &str = "2026-09-01";

fn at(mut body: Value, second: u64) -> Value {
    body["ts"] = json!(second * 1_000);
    body
}

#[tokio::test]
async fn an_order_fills_at_the_second_shown_when_the_replay_has_moved_on() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let day = oracle();
    let shown = day.second(0);
    let strike = atm(&day, shown);
    let seen = ltp(&day, shown, Side::Call, strike).unwrap();
    let reached = shown + 1;
    assert_ne!(ltp(&day, reached, Side::Call, strike).unwrap(), seen);
    let step = json!({"action": "step", "seconds": 1});
    assert_eq!(control(&app, &admin, &id, step).await.status, 200);
    let asked = at(option("CE", EXPIRY, strike, "sell", 1), shown);
    let filled = order(&app, &admin, &id, asked).await;
    assert_eq!(filled.status, 200, "{}", filled.text);
    assert_eq!(filled.body["ts"], shown * 1_000, "{}", filled.text);
    assert_eq!(filled.body["price_paise"], seen, "{}", filled.text);
    let frame_second = filled.body["price_ts"].as_u64().unwrap() / 1_000;
    assert_eq!(filled.body["price_age_seconds"], shown - frame_second);
    assert!(shown - frame_second <= 5);
    assert_eq!(filled.body["price_warning"], Value::Null);
    assert_eq!(filled.body["book"]["legs"][0]["entry_ts"], shown * 1_000);
    let ahead = at(option("CE", EXPIRY, strike, "sell", 1), reached + 1);
    let refused = order(&app, &admin, &id, ahead).await;
    let words = format!(
        "the order was placed at {}, after the replay's {}",
        clock(reached + 1),
        clock(reached)
    );
    assert_eq!(
        refusal(&refused, "order_refused"),
        ("ahead_of_replay".to_string(), words)
    );
    app.stop().await;
}
