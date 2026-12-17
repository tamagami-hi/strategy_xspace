use super::book::{atm, book_of, ltp, option, oracle, order, refusal};
use super::{REPLAYS, app_at, control, opened};
use crate::app::{Auth, Reply, START, TestApp};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::Side;

const EXPIRY: &str = "2026-09-01";
const TIGHT: f64 = 0.0001;

async fn ruled(app: &TestApp, auth: &Auth, id: &str, leg: u16, body: Option<Value>) -> Reply {
    let path = format!("{REPLAYS}/{id}/legs/{leg}/risk");
    let method = match body {
        Some(_) => Method::PUT,
        None => Method::DELETE,
    };
    app.call(method, &path, auth, body).await
}

fn rules(stop: Value, target: Value) -> Value {
    json!({
        "risk": { "stop_loss": stop, "target": target, "check_on": { "type": "ltp" } },
        "reentry": null
    })
}

fn pct(value: f64) -> Value {
    json!({ "type": "pct", "value": value })
}

#[tokio::test]
async fn a_leg_s_rules_are_read_by_the_builder_s_reader_set_and_cleared() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let stranger = app.user(&admin, "ann").await;
    let day = oracle();
    let strike = atm(&day, day.second(0));
    let bought = order(&app, &admin, &id, option("CE", EXPIRY, strike, "buy", 1)).await;
    assert_eq!(bought.status, 200, "{}", bought.text);
    let param = rules(
        json!({ "type": "pct", "value": { "param": "sl" } }),
        Value::Null,
    );
    let refused = ruled(&app, &admin, &id, 1, Some(param)).await;
    assert_eq!(refused.status, 422, "{}", refused.text);
    assert_eq!(
        refused.body["error"]["code"], "validation_failed",
        "{}",
        refused.text
    );
    let details = &refused.body["error"]["details"];
    assert_eq!(details[0]["code"], "E_PARAM_UNKNOWN", "{details}");
    assert_eq!(details[0]["path"], "/risk/stop_loss/value", "{details}");
    let set = rules(pct(25.0), Value::Null);
    let theirs = ruled(&app, &stranger, &id, 1, Some(set.clone())).await;
    assert_eq!(theirs.status, 404, "{}", theirs.text);
    let none = ruled(&app, &admin, &id, 9, Some(set.clone())).await;
    let (code, _) = refusal(&none, "rules_refused");
    assert_eq!(code, "no_leg");
    let saved = ruled(&app, &admin, &id, 1, Some(set.clone())).await;
    assert_eq!(saved.status, 200, "{}", saved.text);
    let leg = &saved.body["legs"][0];
    assert_eq!(leg["risk"], set, "{leg}");
    let entry = leg["entry_paise"].as_f64().unwrap();
    assert_eq!(leg["rules"]["stop_paise"], json!(entry * 0.75), "{leg}");
    let cleared = ruled(&app, &admin, &id, 1, None).await;
    assert_eq!(cleared.status, 200, "{}", cleared.text);
    assert_eq!(
        cleared.body["legs"][0]["risk"],
        Value::Null,
        "{}",
        cleared.text
    );
    app.stop().await;
}

fn first_reached(
    day: &ssp_core::archive::chain::day::DayColumns,
    strike: i64,
    entry: i64,
) -> (u64, &'static str) {
    let (stop, target) = (entry as f64 * (1.0 - TIGHT), entry as f64 * (1.0 + TIGHT));
    let first = day.second(0);
    (1..day.len())
        .map(|frame| day.second(frame))
        .filter(|second| *second > first)
        .find_map(|second| {
            let price = ltp(day, second, Side::Call, strike)? as f64;
            match (price <= stop, price >= target) {
                (true, _) => Some((second, "stop")),
                (_, true) => Some((second, "target")),
                _ => None,
            }
        })
        .unwrap()
}

#[tokio::test]
async fn a_rule_exits_its_leg_one_second_after_the_frame_that_reached_it_and_a_seek_back_shows_it_open()
 {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let day = oracle();
    let first = day.second(0);
    let strike = atm(&day, first);
    let bought = order(&app, &admin, &id, option("CE", EXPIRY, strike, "buy", 1)).await;
    assert_eq!(bought.status, 200, "{}", bought.text);
    let entry = ltp(&day, first, Side::Call, strike).unwrap();
    let saved = ruled(&app, &admin, &id, 1, Some(rules(pct(0.01), pct(0.01)))).await;
    assert_eq!(saved.status, 200, "{}", saved.text);
    let (reached, reason) = first_reached(&day, strike, entry);
    let exit = reached + 1;
    let ahead = json!({ "action": "seek", "ts": (exit + 60) * 1_000 });
    assert_eq!(control(&app, &admin, &id, ahead.clone()).await.status, 200);
    let read = book_of(&app, &admin, &id, "").await.body;
    let exits = &read["legs"][0]["exits"];
    let price = ltp(&day, exit, Side::Call, strike).unwrap();
    assert_eq!(exits[0]["reason"], reason, "{read}");
    assert_eq!(exits[0]["ts"], exit * 1_000, "{read}");
    assert_eq!(exits[0]["price_paise"], price, "{read}");
    assert_eq!(
        read["legs"][0]["rules"]["events"][0]["kind"], "exit",
        "{read}"
    );
    let back = json!({ "action": "seek", "ts": reached * 1_000 });
    let sought = control(&app, &admin, &id, back).await;
    assert_eq!(
        sought.body["state"]["book"]["legs"][0]["exits"],
        json!([]),
        "{}",
        sought.text
    );
    let again = control(&app, &admin, &id, ahead).await;
    assert_eq!(
        again.body["state"]["book"]["legs"][0]["exits"], *exits,
        "{}",
        again.text
    );
    app.stop().await;
}
