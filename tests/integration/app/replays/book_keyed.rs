use super::book::{atm, book_of, clock, option, oracle, order, refusal};
use super::{app_at, control, opened};
use crate::app::START;
use serde_json::{Value, json};

const EXPIRY: &str = "2026-09-01";
const KEY: &str = "0193a2b4-5c6d-7e8f-9a0b-1c2d3e4f5a6b";

fn keyed(mut body: Value, key: &str) -> Value {
    body["key"] = json!(key);
    body
}

#[tokio::test]
async fn an_order_sent_twice_with_one_key_books_once_and_answers_its_first_fill() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let day = oracle();
    let strike = atm(&day, day.second(0));
    let asked = keyed(option("CE", EXPIRY, strike, "sell", 1), KEY);
    let first = order(&app, &admin, &id, asked.clone()).await;
    assert_eq!(first.status, 200, "{}", first.text);
    let again = order(&app, &admin, &id, asked).await;
    assert_eq!(again.status, 200, "{}", again.text);
    assert_eq!(again.body["repeated"], true, "{}", again.text);
    assert_eq!(again.body["opened_leg"], first.body["opened_leg"]);
    assert_eq!(again.body["price_paise"], first.body["price_paise"]);
    assert_eq!(again.body["book"]["legs"].as_array().map(Vec::len), Some(1));
    let book = book_of(&app, &admin, &id, "").await;
    assert_eq!(
        book.body["legs"].as_array().map(Vec::len),
        Some(1),
        "{}",
        book.text
    );
    let other = keyed(option("CE", EXPIRY, strike, "sell", 2), KEY);
    let reused = order(&app, &admin, &id, other).await;
    let words = "the key was sent before with another order".to_string();
    assert_eq!(
        refusal(&reused, "order_refused"),
        ("key_reused".to_string(), words)
    );
    let fresh = order(&app, &admin, &id, option("CE", EXPIRY, strike, "sell", 1)).await;
    assert_eq!(fresh.status, 200, "{}", fresh.text);
    assert_eq!(fresh.body["book"]["legs"].as_array().map(Vec::len), Some(2));
    let bad = keyed(option("CE", EXPIRY, strike, "sell", 1), "not a key");
    assert_eq!(order(&app, &admin, &id, bad).await.status, 400);
    app.stop().await;
}

#[tokio::test]
async fn a_refused_order_s_key_is_free_to_retry_once_the_replay_reaches_its_second() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let day = oracle();
    let first = day.second(0);
    let later = first + 5;
    let mut asked = keyed(option("CE", EXPIRY, atm(&day, first), "sell", 1), KEY);
    asked["ts"] = json!(later * 1_000);
    let ahead = order(&app, &admin, &id, asked.clone()).await;
    assert_eq!(refusal(&ahead, "order_refused").0, "ahead_of_replay");
    let step = json!({"action": "step", "seconds": 5});
    assert_eq!(control(&app, &admin, &id, step).await.status, 200);
    let retried = order(&app, &admin, &id, asked.clone()).await;
    assert_eq!(retried.status, 200, "{}", retried.text);
    assert_eq!(retried.body["repeated"], Value::Null, "{}", retried.text);
    assert_eq!(retried.body["ts"], later * 1_000, "{}", retried.text);
    let again = order(&app, &admin, &id, asked).await;
    assert_eq!(again.body["repeated"], true, "{}", again.text);
    assert_eq!(again.body["book"]["legs"].as_array().map(Vec::len), Some(1));
    app.stop().await;
}

#[tokio::test]
async fn a_key_whose_fill_a_seek_back_hides_is_refused_until_the_replay_reaches_it_again() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let day = oracle();
    let first = day.second(0);
    let later = first + 5;
    let step = json!({"action": "step", "seconds": 5});
    assert_eq!(control(&app, &admin, &id, step).await.status, 200);
    let asked = keyed(option("CE", EXPIRY, atm(&day, later), "sell", 1), KEY);
    let sold = order(&app, &admin, &id, asked.clone()).await;
    assert_eq!(sold.status, 200, "{}", sold.text);
    let back = json!({"action": "seek", "ts": first * 1_000});
    assert_eq!(control(&app, &admin, &id, back).await.status, 200);
    let hidden = order(&app, &admin, &id, asked.clone()).await;
    let words = format!(
        "the order was placed at {}, after the replay's {}",
        clock(later),
        clock(first)
    );
    assert_eq!(
        refusal(&hidden, "order_refused"),
        ("ahead_of_replay".to_string(), words)
    );
    let book = book_of(&app, &admin, &id, "").await;
    assert_eq!(book.body["legs"], json!([]), "{}", book.text);
    let ahead = json!({"action": "seek", "ts": later * 1_000});
    assert_eq!(control(&app, &admin, &id, ahead).await.status, 200);
    let shown = order(&app, &admin, &id, asked).await;
    assert_eq!(shown.status, 200, "{}", shown.text);
    assert_eq!(shown.body["repeated"], true, "{}", shown.text);
    assert_eq!(shown.body["ts"], sold.body["ts"], "{}", shown.text);
    assert_eq!(shown.body["book"]["legs"].as_array().map(Vec::len), Some(1));
    app.stop().await;
}
