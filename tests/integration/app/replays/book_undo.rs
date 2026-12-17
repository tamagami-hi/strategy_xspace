use super::book::{atm, book_of, option, oracle, order, refusal};
use super::{REPLAYS, app_at, opened};
use crate::app::{Auth, Reply, START, TestApp};
use reqwest::Method;
use serde_json::{Value, json};

const EXPIRY: &str = "2026-09-01";

async fn undo(app: &TestApp, auth: &Auth, id: &str, leg: u16) -> Reply {
    let path = format!("{REPLAYS}/{id}/legs/{leg}");
    app.call(Method::DELETE, &path, auth, None).await
}

#[tokio::test]
async fn an_undone_leg_leaves_the_book_and_the_replay_s_state_as_if_it_was_never_placed() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let stranger = app.user(&admin, "ann").await;
    let day = oracle();
    let strike = atm(&day, day.second(0));
    let asked = option("CE", EXPIRY, strike, "buy", 2);
    let bought = order(&app, &admin, &id, asked).await;
    assert_eq!(bought.status, 200, "{}", bought.text);
    assert_eq!(bought.body["opened_leg"], 1, "{}", bought.text);
    let theirs = undo(&app, &stranger, &id, 1).await;
    assert_eq!(theirs.status, 404, "{}", theirs.text);
    let undone = undo(&app, &admin, &id, 1).await;
    assert_eq!(undone.status, 200, "{}", undone.text);
    assert_eq!(undone.body["legs"], json!([]), "{}", undone.text);
    assert_eq!(undone.body["realised_paise"], 0, "{}", undone.text);
    assert_eq!(undone.body["total_paise"], 0, "{}", undone.text);
    let read = book_of(&app, &admin, &id, "").await.body;
    assert_eq!(read["legs"], json!([]), "{read}");
    let state = app
        .call(Method::GET, &format!("{REPLAYS}/{id}"), &admin, None)
        .await;
    assert_eq!(state.body["book"]["legs"], json!([]), "{}", state.text);
    assert_eq!(state.body["pnl"]["realised_paise"], 0, "{}", state.text);
    let again = undo(&app, &admin, &id, 1).await;
    let (code, words) = refusal(&again, "book_refused");
    assert_eq!(code, "no_leg");
    assert!(words.starts_with("the book holds no leg 1 at "), "{words}");
    assert_eq!(read["refused"], Value::Array(Vec::new()), "{read}");
    app.stop().await;
}
