use super::book::{atm, book_of, ltp, option, oracle, order};
use super::{app_at, control, opened};
use crate::app::START;
use serde_json::json;
use ssp_core::archive::chain::columns::Side;

const EXPIRY: &str = "2026-09-01";

#[tokio::test]
async fn a_buy_after_seeking_back_opens_its_own_leg_and_the_book_shows_nothing_placed_later() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let day = oracle();
    let first = day.second(0);
    let later = first + 5;
    let strike = atm(&day, first);
    let step = json!({"action": "step", "seconds": 5});
    assert_eq!(control(&app, &admin, &id, step).await.status, 200);
    let sold = order(&app, &admin, &id, option("CE", EXPIRY, strike, "sell", 1)).await;
    assert_eq!(sold.status, 200, "{}", sold.text);
    let back = json!({"action": "seek", "ts": first * 1_000});
    let sought = control(&app, &admin, &id, back).await;
    assert_eq!(sought.status, 200, "{}", sought.text);
    let state = &sought.body["state"];
    assert_eq!(state["book"]["legs"], json!([]), "{state}");
    assert_eq!(state["positions"], json!([]), "{state}");
    assert_eq!(state["book"]["total_paise"], 0, "{state}");
    let bought = order(&app, &admin, &id, option("CE", EXPIRY, strike, "buy", 1)).await;
    assert_eq!(bought.status, 200, "{}", bought.text);
    assert_eq!(bought.body["closed"], json!([]), "{}", bought.text);
    assert_eq!(bought.body["opened_leg"], 2, "{}", bought.text);
    let entry = ltp(&day, first, Side::Call, strike).unwrap();
    let read = book_of(&app, &admin, &id, "").await.body;
    let legs = read["legs"].as_array().unwrap();
    assert_eq!(legs.len(), 1, "{read}");
    assert_eq!(legs[0]["id"], 2, "{read}");
    assert_eq!(legs[0]["entry_paise"], entry, "{read}");
    let ahead = json!({"action": "seek", "ts": later * 1_000});
    let forward = control(&app, &admin, &id, ahead).await;
    assert_eq!(forward.status, 200, "{}", forward.text);
    let both = &forward.body["state"]["book"]["legs"];
    assert_eq!(both.as_array().unwrap().len(), 2, "{both}");
    assert_eq!(both[0]["lots"], 1, "{both}");
    app.stop().await;
}
