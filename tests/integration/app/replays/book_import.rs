use super::book::{atm, book_of, clock, option, oracle, order, refusal};
use super::{REPLAYS, app_at, control, opened};
use crate::app::{Auth, Reply, START, TestApp};
use reqwest::Method;
use serde_json::{Value, json};

const EXPIRY: &str = "2026-09-01";

async fn import(app: &TestApp, auth: &Auth, id: &str, body: Value) -> Reply {
    let path = format!("{REPLAYS}/{id}/book");
    app.call(Method::POST, &path, auth, Some(body)).await
}

async fn exported(app: &TestApp, auth: &Auth, id: &str) -> Value {
    let reply = book_of(app, auth, id, "?format=json").await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let disposition = reply.headers["content-disposition"].to_str().unwrap();
    assert_eq!(
        disposition,
        "attachment; filename=\"book-NIFTY-2026-08-27.json\""
    );
    reply.body
}

async fn traded(app: &TestApp, auth: &Auth, id: &str) {
    let strike = atm(&oracle(), oracle().second(0));
    for (kind, side) in [("CE", "sell"), ("PE", "sell")] {
        let placed = order(app, auth, id, option(kind, EXPIRY, strike, side, 2)).await;
        assert_eq!(placed.status, 200, "{}", placed.text);
    }
    let step = json!({"action": "step", "seconds": 2});
    assert_eq!(control(app, auth, id, step).await.status, 200);
    let exit = order(app, auth, id, option("CE", EXPIRY, strike, "buy", 1)).await;
    assert_eq!(exit.status, 200, "{}", exit.text);
}

#[tokio::test]
async fn an_exported_book_imports_to_the_same_legs() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let first = opened(&app, &admin).await;
    traded(&app, &admin, &first).await;
    let file = exported(&app, &admin, &first).await;
    assert_eq!(file["format"], "ssp-manual-book", "{file}");
    assert_eq!(file["version"], 1);
    assert_eq!(file["underlying"], "NIFTY");
    assert_eq!(file["date"], "2026-08-27");
    let legs = file["legs"].as_array().unwrap();
    assert_eq!(legs.len(), 2, "{file}");
    assert_eq!(legs[0]["exits"].as_array().unwrap().len(), 1, "{file}");
    let before = book_of(&app, &admin, &first, "").await.body;
    let second = opened(&app, &admin).await;
    let step = json!({"action": "step", "seconds": 2});
    assert_eq!(control(&app, &admin, &second, step).await.status, 200);
    let imported = import(&app, &admin, &second, file.clone()).await;
    assert_eq!(imported.status, 200, "{}", imported.text);
    let after = book_of(&app, &admin, &second, "").await.body;
    assert_eq!(after, imported.body);
    assert_eq!(after, before);
    let again = exported(&app, &admin, &second).await;
    assert_eq!(again["legs"], file["legs"]);
    app.stop().await;
}

#[tokio::test]
async fn a_book_of_another_underlying_or_naming_what_the_day_lacks_is_refused() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    traded(&app, &admin, &id).await;
    let file = exported(&app, &admin, &id).await;
    let held = book_of(&app, &admin, &id, "").await.body;
    let mut other = file.clone();
    other["underlying"] = json!("BANKNIFTY");
    for leg in other["legs"].as_array_mut().unwrap() {
        let instrument = &mut leg["instrument"];
        let key = instrument["key"]
            .as_str()
            .unwrap()
            .replace(":NIFTY:", ":BANKNIFTY:");
        instrument["key"] = json!(key);
        instrument["underlying"] = json!("BANKNIFTY");
    }
    let refused = import(&app, &admin, &id, other).await;
    let words = "the book is BANKNIFTY's and the replay is NIFTY's".to_string();
    assert_eq!(
        refusal(&refused, "book_refused"),
        ("another_underlying".to_string(), words)
    );
    let mut later = file.clone();
    let moved = &mut later["legs"][1]["instrument"];
    moved["expiry"] = json!("2026-09-08");
    let key = moved["key"].as_str().unwrap().replace(EXPIRY, "2026-09-08");
    moved["key"] = json!(key);
    let refused = import(&app, &admin, &id, later).await;
    let words = "leg 2: the day's chain expires on 2026-09-01, not on 2026-09-08".to_string();
    assert_eq!(
        refusal(&refused, "book_refused"),
        ("not_in_day".to_string(), words)
    );
    let mut format = file.clone();
    format["format"] = json!("a spreadsheet");
    assert_eq!(import(&app, &admin, &id, format).await.status, 400);
    let mut over = file.clone();
    over["legs"][0]["exits"][0]["lots"] = json!(3);
    let refused = import(&app, &admin, &id, over).await;
    assert_eq!(refused.status, 400, "{}", refused.text);
    assert_eq!(
        refused.body["error"]["details"][0]["path"], "legs[0].exits",
        "{}",
        refused.text
    );
    assert_eq!(book_of(&app, &admin, &id, "").await.body, held);
    app.stop().await;
}

fn refused_words(reply: &Reply, code: &str, words: String) {
    assert_eq!(refusal(reply, "book_refused"), (code.to_string(), words));
}

fn rupees(value: &Value) -> String {
    let paise = value.as_i64().unwrap();
    match paise % 100 {
        0 => (paise / 100).to_string(),
        part => format!("{}.{part:02}", paise / 100),
    }
}

#[tokio::test]
async fn a_book_off_the_replay_s_day_its_times_or_its_prices_is_refused_and_named() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    traded(&app, &admin, &id).await;
    let file = exported(&app, &admin, &id).await;
    let held = book_of(&app, &admin, &id, "").await.body;
    let entry_ms = file["legs"][0]["entry_ts"].as_u64().unwrap();
    let exit_ms = file["legs"][0]["exits"][0]["ts"].as_u64().unwrap();
    let (entry, exit) = (clock(entry_ms / 1_000), clock(exit_ms / 1_000));
    let mut day = file.clone();
    day["date"] = json!("2026-08-28");
    let words = "the book is of 2026-08-28 and the replay of 2026-08-27".to_string();
    refused_words(&import(&app, &admin, &id, day).await, "another_day", words);
    let mut earlier = file.clone();
    earlier["legs"][0]["entry_ts"] = json!(entry_ms - 86_400_000);
    let words = format!("leg 1: 2026-08-26 {entry} is not on the replay's day, 2026-08-27");
    refused_words(
        &import(&app, &admin, &id, earlier).await,
        "another_day",
        words,
    );
    let mut priced = file.clone();
    let seen = file["legs"][0]["entry_paise"].clone();
    priced["legs"][0]["entry_paise"] = json!(seen.as_i64().unwrap() + 5);
    let words = format!(
        "leg 1: the entry at {entry} is ₹{} in the book, and the day's last price then was ₹{}",
        rupees(&priced["legs"][0]["entry_paise"]),
        rupees(&seen)
    );
    refused_words(
        &import(&app, &admin, &id, priced).await,
        "other_price",
        words,
    );
    let mut exit_priced = file.clone();
    let paid = file["legs"][0]["exits"][0]["price_paise"].clone();
    exit_priced["legs"][0]["exits"][0]["price_paise"] = json!(paid.as_i64().unwrap() + 5);
    let words = format!(
        "leg 1: the exit at {exit} is ₹{} in the book, and the day's last price then was ₹{}",
        rupees(&exit_priced["legs"][0]["exits"][0]["price_paise"]),
        rupees(&paid)
    );
    refused_words(
        &import(&app, &admin, &id, exit_priced).await,
        "other_price",
        words,
    );
    let mut before = file.clone();
    before["legs"][0]["exits"][0]["ts"] = json!(entry_ms - 1_000);
    let reply = import(&app, &admin, &id, before).await;
    assert_eq!(reply.status, 400, "{}", reply.text);
    let path = &reply.body["error"]["details"][0]["path"];
    assert_eq!(path, "legs[0].exits[0].ts", "{}", reply.text);
    let mut undated = file.clone();
    undated.as_object_mut().unwrap().remove("date");
    assert_eq!(import(&app, &admin, &id, undated).await.status, 400);
    assert_eq!(book_of(&app, &admin, &id, "").await.body, held);
    let fresh = opened(&app, &admin).await;
    let start = clock(oracle().second(0));
    let words = format!("leg 1: {exit} is after the replay's {start}: move the replay there first");
    refused_words(
        &import(&app, &admin, &fresh, file).await,
        "after_replay",
        words,
    );
    app.stop().await;
}

#[tokio::test]
async fn an_import_clears_the_order_keys_so_a_key_used_before_books_again() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let strike = atm(&oracle(), oracle().second(0));
    let mut asked = option("CE", EXPIRY, strike, "sell", 1);
    asked["key"] = json!("0193a2b4-5c6d-7e8f-9a0b-1c2d3e4f5a6c");
    let first = order(&app, &admin, &id, asked.clone()).await;
    assert_eq!(first.status, 200, "{}", first.text);
    let file = exported(&app, &admin, &id).await;
    let imported = import(&app, &admin, &id, file).await;
    assert_eq!(imported.status, 200, "{}", imported.text);
    let again = order(&app, &admin, &id, asked).await;
    assert_eq!(again.status, 200, "{}", again.text);
    assert_eq!(again.body["repeated"], Value::Null, "{}", again.text);
    assert_eq!(again.body["opened_leg"], 2, "{}", again.text);
    let legs = again.body["book"]["legs"].as_array().map(Vec::len);
    assert_eq!(legs, Some(2), "{}", again.text);
    app.stop().await;
}

fn detail_path(reply: &Reply) -> String {
    assert_eq!(reply.status, 400, "{}", reply.text);
    reply.body["error"]["details"][0]["path"]
        .as_str()
        .unwrap_or_default()
        .to_string()
}

#[tokio::test]
async fn an_export_made_before_keys_imports_to_the_same_legs_and_a_named_key_must_agree() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let first = opened(&app, &admin).await;
    traded(&app, &admin, &first).await;
    let file = exported(&app, &admin, &first).await;
    let named = &file["legs"][0]["instrument"];
    let strike = named["strike_paise"].as_i64().unwrap();
    let kind = named["kind"].as_str().unwrap();
    let key = format!("OPT:NFO:NIFTY:{EXPIRY}:{strike}:{kind}");
    assert_eq!(named["key"], key, "{file}");
    assert_eq!(named["underlying"], "NIFTY", "{file}");
    let before = book_of(&app, &admin, &first, "").await.body;
    let mut old = file.clone();
    for leg in old["legs"].as_array_mut().unwrap() {
        let instrument = leg["instrument"].as_object_mut().unwrap();
        instrument.remove("key");
        instrument.remove("underlying");
    }
    let second = opened(&app, &admin).await;
    let step = json!({"action": "step", "seconds": 2});
    assert_eq!(control(&app, &admin, &second, step).await.status, 200);
    let mut other = file.clone();
    other["legs"][0]["instrument"]["key"] =
        json!(format!("OPT:NFO:NIFTY:{EXPIRY}:{}:{kind}", strike + 5_000));
    let refused = import(&app, &admin, &second, other).await;
    assert_eq!(detail_path(&refused), "legs[0].instrument.key");
    let mut numeric = file.clone();
    numeric["legs"][0]["instrument"]["key"] = json!("72");
    let refused = import(&app, &admin, &second, numeric).await;
    assert_eq!(
        refused.body["error"]["code"], "key_malformed",
        "{}",
        refused.text
    );
    let mut elsewhere = file.clone();
    elsewhere["legs"][1]["instrument"]["underlying"] = json!("BANKNIFTY");
    let refused = import(&app, &admin, &second, elsewhere).await;
    assert_eq!(detail_path(&refused), "legs[1].instrument.underlying");
    let imported = import(&app, &admin, &second, old).await;
    assert_eq!(imported.status, 200, "{}", imported.text);
    assert_eq!(book_of(&app, &admin, &second, "").await.body, before);
    assert_eq!(exported(&app, &admin, &second).await["legs"], file["legs"]);
    app.stop().await;
}
