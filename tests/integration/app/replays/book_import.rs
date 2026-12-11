use super::book::{atm, book_of, option, oracle, order, refusal};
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
    let refused = import(&app, &admin, &id, other).await;
    let words = "the book is BANKNIFTY's and the replay is NIFTY's".to_string();
    assert_eq!(
        refusal(&refused, "book_refused"),
        ("another_underlying".to_string(), words)
    );
    let mut later = file.clone();
    later["legs"][1]["instrument"]["expiry"] = json!("2026-09-08");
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
