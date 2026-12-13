use super::book::{NIFTY_LOT, atm, ltp, option, oracle, order, refusal};
use super::{REPLAYS, app_at, control, listen, opened, run_clock, until_state};
use crate::app::{Auth, Reply, START, TestApp};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::Side;
use ssp_core::archive::chain::day::DayColumns;
use time::Duration;

const EXPIRY: &str = "2026-09-01";

pub async fn add_alert(app: &TestApp, auth: &Auth, id: &str, body: Value) -> Reply {
    let path = format!("{REPLAYS}/{id}/alerts");
    app.call(Method::POST, &path, auth, Some(body)).await
}

pub async fn edit_alert(app: &TestApp, auth: &Auth, id: &str, alert: u64, body: Value) -> Reply {
    let path = format!("{REPLAYS}/{id}/alerts/{alert}");
    app.call(Method::PUT, &path, auth, Some(body)).await
}

async fn remove_alert(app: &TestApp, auth: &Auth, id: &str, alert: u64) -> Reply {
    let path = format!("{REPLAYS}/{id}/alerts/{alert}");
    app.call(Method::DELETE, &path, auth, None).await
}

pub async fn alerts_of(app: &TestApp, auth: &Auth, id: &str) -> Vec<Value> {
    let path = format!("{REPLAYS}/{id}/alerts");
    let reply = app.call(Method::GET, &path, auth, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body["alerts"].as_array().unwrap().clone()
}

pub fn added(reply: &Reply) -> u64 {
    assert_eq!(reply.status, 201, "{}", reply.text);
    reply.body["id"].as_u64().unwrap()
}

pub async fn seek(app: &TestApp, auth: &Auth, id: &str, second: u64) {
    let body = json!({"action": "seek", "ts": second * 1_000});
    let reply = control(app, auth, id, body).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
}

fn first_from(day: &DayColumns, reached: impl Fn(u64) -> bool) -> u64 {
    let first = day.second(0);
    let last = day.second(day.len() - 1);
    (first + 1..=last).find(|second| reached(*second)).unwrap()
}

fn fired(alerts: &[Value], alert: u64) -> Option<u64> {
    let found = alerts.iter().find(|one| one["id"] == alert).unwrap();
    found["fired_ts"].as_u64()
}

async fn bought_call(app: &TestApp, auth: &Auth, id: &str, day: &DayColumns) -> (i64, i64) {
    let first = day.second(0);
    let strike = atm(day, first);
    let bought = order(app, auth, id, option("CE", EXPIRY, strike, "buy", 1)).await;
    assert_eq!(bought.status, 200, "{}", bought.text);
    (strike, ltp(day, first, Side::Call, strike).unwrap())
}

#[tokio::test]
async fn a_target_fires_once_at_the_first_second_the_mtm_reaches_it_at_any_speed() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let day = oracle();
    let first = day.second(0);
    let (strike, entry) = bought_call(&app, &admin, &id, &day).await;
    let mtm = |second| (ltp(&day, second, Side::Call, strike).unwrap() - entry) * NIFTY_LOT;
    let level = 3 * 100 * NIFTY_LOT;
    let reached = first_from(&day, |second| mtm(second) >= level);
    assert!(reached > first + 1, "the target is reached at {reached}");
    let target = added(
        &add_alert(
            &app,
            &admin,
            &id,
            json!({"kind": "target", "level_paise": level}),
        )
        .await,
    );
    let listed = alerts_of(&app, &admin, &id).await;
    assert_eq!(listed[0]["kind"], "target", "{listed:?}");
    assert_eq!(listed[0]["level_paise"], level, "{listed:?}");
    assert_eq!(listed[0]["set_ts"], first * 1_000, "{listed:?}");
    assert_eq!(listed[0]["fired_ts"], Value::Null, "{listed:?}");
    let heard = listen(&app, &admin, &id).await;
    control(&app, &admin, &id, json!({"action": "speed", "speed": 60})).await;
    control(&app, &admin, &id, json!({"action": "play"})).await;
    run_clock(&app, 3, Duration::milliseconds(500)).await;
    let state = until_state(&heard, |state| state["alerts"][0]["fired_ts"].is_u64()).await;
    assert_eq!(state["alerts"][0]["fired_ts"], reached * 1_000, "{state}");
    assert_eq!(state["alerts"][0]["fired_paise"], mtm(reached), "{state}");
    heard.hang_up();
    let later = alerts_of(&app, &admin, &id).await;
    assert_eq!(fired(&later, target), Some(reached * 1_000), "{later:?}");
    control(&app, &admin, &id, json!({"action": "pause"})).await;
    seek(&app, &admin, &id, first).await;
    let again = added(
        &add_alert(
            &app,
            &admin,
            &id,
            json!({"kind": "target", "level_paise": level}),
        )
        .await,
    );
    for _ in first..reached + 3 {
        let reply = control(&app, &admin, &id, json!({"action": "step", "seconds": 1})).await;
        assert_eq!(reply.status, 200, "{}", reply.text);
    }
    let stepped = alerts_of(&app, &admin, &id).await;
    assert_eq!(fired(&stepped, again), Some(reached * 1_000), "{stepped:?}");
    assert_eq!(
        fired(&stepped, target),
        Some(reached * 1_000),
        "{stepped:?}"
    );
    assert_eq!(stepped.len(), 2, "{stepped:?}");
    app.stop().await;
}

#[tokio::test]
async fn a_stop_loss_on_a_short_straddle_fires_at_the_first_second_the_loss_reaches_it() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let day = oracle();
    let first = day.second(0);
    let strike = atm(&day, first);
    for kind in ["CE", "PE"] {
        let sold = order(&app, &admin, &id, option(kind, EXPIRY, strike, "sell", 1)).await;
        assert_eq!(sold.status, 200, "{}", sold.text);
    }
    let price = |side, second| ltp(&day, second, side, strike).unwrap();
    let mtm = |second| {
        let call = price(Side::Call, first) - price(Side::Call, second);
        let put = price(Side::Put, first) - price(Side::Put, second);
        (call + put) * NIFTY_LOT
    };
    let loss = 30_000;
    let reached = first_from(&day, |second| mtm(second) <= -loss);
    assert!(reached > first + 1, "the stop is reached at {reached}");
    let last = day.second(day.len() - 1);
    assert!(mtm(last) > -300_000, "{}", mtm(last));
    let stop = added(
        &add_alert(
            &app,
            &admin,
            &id,
            json!({"kind": "stop_loss", "level_paise": loss}),
        )
        .await,
    );
    let beyond = json!({"kind": "stop_loss", "level_paise": 300_000});
    let beyond = added(&add_alert(&app, &admin, &id, beyond).await);
    seek(&app, &admin, &id, last).await;
    let alerts = alerts_of(&app, &admin, &id).await;
    assert_eq!(fired(&alerts, stop), Some(reached * 1_000), "{alerts:?}");
    assert_eq!(alerts[0]["fired_paise"], mtm(reached), "{alerts:?}");
    assert_eq!(fired(&alerts, beyond), None, "{alerts:?}");
    let state = app
        .call(Method::GET, &format!("{REPLAYS}/{id}"), &admin, None)
        .await;
    assert_eq!(state.body["alerts"], json!(alerts), "{}", state.text);
    app.stop().await;
}

#[tokio::test]
async fn editing_an_alert_that_has_not_fired_moves_its_level_and_a_fired_one_stays() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let day = oracle();
    let first = day.second(0);
    let (strike, entry) = bought_call(&app, &admin, &id, &day).await;
    let mtm = |second| (ltp(&day, second, Side::Call, strike).unwrap() - entry) * NIFTY_LOT;
    let far = 100_000_000;
    let level = 4 * 100 * NIFTY_LOT;
    let reached = first_from(&day, |second| mtm(second) >= level);
    let target = added(
        &add_alert(
            &app,
            &admin,
            &id,
            json!({"kind": "target", "level_paise": far}),
        )
        .await,
    );
    let spare = added(
        &add_alert(
            &app,
            &admin,
            &id,
            json!({"kind": "target", "level_paise": far}),
        )
        .await,
    );
    for (body, path) in [
        (json!({"kind": "target"}), "level_paise"),
        (json!({"kind": "target", "level_paise": 0}), "level_paise"),
        (json!({"kind": "delta"}), "level"),
        (json!({"kind": "underlying", "level": 2.0}), "level_paise"),
        (json!({"kind": "gamma", "level": 2.0}), "kind"),
        (json!({"kind": "underlying", "level_paise": 100}), "crosses"),
        (
            json!({"kind": "delta", "level": 0.5, "crosses": "sideways"}),
            "crosses",
        ),
        (
            json!({"kind": "target", "level_paise": 100, "crosses": "above"}),
            "crosses",
        ),
    ] {
        let refused = edit_alert(&app, &admin, &id, target, body.clone()).await;
        assert_eq!(refused.status, 400, "{body}: {}", refused.text);
        assert_eq!(
            refused.body["error"]["details"][0]["path"], path,
            "{}",
            refused.text
        );
        let refused = add_alert(&app, &admin, &id, body.clone()).await;
        assert_eq!(refused.status, 400, "{body}: {}", refused.text);
    }
    let moved = edit_alert(
        &app,
        &admin,
        &id,
        target,
        json!({"kind": "target", "level_paise": level}),
    )
    .await;
    assert_eq!(moved.status, 200, "{}", moved.text);
    assert_eq!(moved.body["level_paise"], level, "{}", moved.text);
    let gone = remove_alert(&app, &admin, &id, spare).await;
    assert_eq!(gone.status, 204, "{}", gone.text);
    seek(&app, &admin, &id, reached + 2).await;
    let alerts = alerts_of(&app, &admin, &id).await;
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert_eq!(alerts[0]["level_paise"], level, "{alerts:?}");
    assert_eq!(fired(&alerts, target), Some(reached * 1_000), "{alerts:?}");
    let late = edit_alert(
        &app,
        &admin,
        &id,
        target,
        json!({"kind": "target", "level_paise": far}),
    )
    .await;
    assert_eq!(refusal(&late, "alert_refused").0, "alert_fired");
    assert_eq!(
        refusal(
            &remove_alert(&app, &admin, &id, target).await,
            "alert_refused"
        )
        .0,
        "alert_fired"
    );
    let missing = edit_alert(
        &app,
        &admin,
        &id,
        9,
        json!({"kind": "target", "level_paise": level}),
    )
    .await;
    assert_eq!(refusal(&missing, "alert_refused").0, "no_alert");
    let ann = app.user(&admin, "ann").await;
    assert_eq!(
        add_alert(
            &app,
            &ann,
            &id,
            json!({"kind": "target", "level_paise": level})
        )
        .await
        .status,
        404
    );
    assert_eq!(
        alerts_of(&app, &admin, &id).await[0]["fired_ts"],
        reached * 1_000
    );
    assert!(reached > first);
    app.stop().await;
}
