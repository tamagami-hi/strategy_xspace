use super::{REPLAYS, app_at, control, listen, opened, until_state};
use crate::app::{Auth, Reply, START, TestApp};
use crate::archive::fixtures;
use crate::limits::support::archived;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{PriceField, Side, WIRE_ORDER};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::chain::header::IST;
use ssp_core::archive::layout::Underlying;
use ssp_core::view::atm::atm_of;
use std::collections::BTreeSet;
use time::macros::date;
use time::{Date, OffsetDateTime};

pub const NIFTY_LOT: i64 = 65;
const EXPIRY: &str = "2026-09-01";
const SLID_DAY: &str = "2026-08-31";
const ATTACHED: &str =
    "a manual book is kept only on a replay with no strategy, and this replay follows one";

pub async fn order(app: &TestApp, auth: &Auth, id: &str, body: Value) -> Reply {
    let path = format!("{REPLAYS}/{id}/orders");
    app.call(Method::POST, &path, auth, Some(body)).await
}

pub async fn book_of(app: &TestApp, auth: &Auth, id: &str, query: &str) -> Reply {
    let path = format!("{REPLAYS}/{id}/book{query}");
    app.call(Method::GET, &path, auth, None).await
}

pub fn option(kind: &str, expiry: &str, strike: i64, side: &str, lots: i64) -> Value {
    json!({
        "instrument": {"kind": kind, "expiry": expiry, "strike_paise": strike},
        "side": side,
        "lots": lots,
    })
}

pub fn oracle() -> DayColumns {
    oracle_of(date!(2026 - 08 - 27))
}

fn oracle_of(date: Date) -> DayColumns {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    DayColumns::open(&fixtures(), nifty, date, &WIRE_ORDER).unwrap()
}

pub fn ltp(day: &DayColumns, second: u64, side: Side, strike: i64) -> Option<i64> {
    let frame = day.at_or_before(second)?;
    let position = day.strikes(frame).binary_search(&strike).ok()?;
    day.price(frame, side, PriceField::Ltp, position)
}

pub fn atm(day: &DayColumns, second: u64) -> i64 {
    let frame = day.at_or_before(second).unwrap();
    let strikes = day.strikes(frame);
    strikes[atm_of(strikes, day.spot(frame).unwrap()).unwrap()]
}

pub fn clock(second: u64) -> String {
    let at = OffsetDateTime::from_unix_timestamp(second as i64).unwrap();
    let time = at.to_offset(IST).time();
    format!(
        "{:02}:{:02}:{:02}",
        time.hour(),
        time.minute(),
        time.second()
    )
}

pub fn refusal(reply: &Reply, code: &str) -> (String, String) {
    assert_eq!(reply.status, 422, "{}", reply.text);
    assert_eq!(reply.body["error"]["code"], code, "{}", reply.text);
    let detail = &reply.body["error"]["details"][0];
    let words = detail["words"].as_str().unwrap_or_default().to_string();
    assert_eq!(
        reply.body["error"]["message"],
        words.as_str(),
        "{}",
        reply.text
    );
    (
        detail["code"].as_str().unwrap_or_default().to_string(),
        words,
    )
}

async fn stepped(app: &TestApp, auth: &Auth, id: &str, seconds: u64) -> Value {
    let body = json!({"action": "step", "seconds": seconds});
    let reply = control(app, auth, id, body).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body["state"].clone()
}

#[tokio::test]
async fn a_sold_atm_call_fills_at_the_second_s_last_price_and_its_mtm_follows_the_next() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let heard = listen(&app, &admin, &id).await;
    let day = oracle();
    let first = day.second(0);
    let strike = atm(&day, first);
    let entry = ltp(&day, first, Side::Call, strike).unwrap();
    let next = ltp(&day, first + 1, Side::Call, strike).unwrap();
    assert_ne!(entry, next);
    let filled = order(&app, &admin, &id, option("CE", EXPIRY, strike, "sell", 1)).await;
    assert_eq!(filled.status, 200, "{}", filled.text);
    assert_eq!(filled.body["ts"], first * 1_000);
    assert_eq!(filled.body["price_paise"], entry, "{}", filled.text);
    assert_eq!(filled.body["quantity"], NIFTY_LOT, "{}", filled.text);
    assert_eq!(filled.body["opened_leg"], 1, "{}", filled.text);
    let heard_leg = until_state(&heard, |state| {
        state["book"]["legs"]
            .as_array()
            .is_some_and(|legs| legs.len() == 1)
    })
    .await;
    assert_eq!(heard_leg["book"]["legs"][0]["entry_paise"], entry);
    let state = stepped(&app, &admin, &id, 1).await;
    let short_mtm = (entry - next) * NIFTY_LOT;
    let leg = &state["book"]["legs"][0];
    assert_eq!(leg["ltp_paise"], next, "{state}");
    assert_eq!(leg["mtm_paise"], short_mtm, "{state}");
    assert_eq!(leg["side"], "sell");
    assert_eq!(leg["quantity"], NIFTY_LOT);
    assert_eq!(state["book"]["unrealised_paise"], short_mtm);
    assert_eq!(state["book"]["total_paise"], short_mtm);
    let position = &state["positions"][0];
    assert_eq!(position["qty"], -NIFTY_LOT, "{state}");
    assert_eq!(position["pnl_paise"], short_mtm, "{state}");
    assert_eq!(state["pnl"]["unrealised_paise"], short_mtm, "{state}");
    let read = book_of(&app, &admin, &id, "").await;
    assert_eq!(read.status, 200, "{}", read.text);
    assert_eq!(read.body, state["book"]);
    let ann = app.user(&admin, "ann").await;
    let theirs = order(&app, &ann, &id, option("CE", EXPIRY, strike, "buy", 1)).await;
    assert_eq!(theirs.status, 404, "{}", theirs.text);
    assert_eq!(book_of(&app, &ann, &id, "").await.status, 404);
    heard.hang_up();
    app.stop().await;
}

fn off_axis(day: &DayColumns) -> (u64, i64) {
    let every: BTreeSet<i64> = (0..day.len())
        .flat_map(|frame| day.strikes(frame).to_vec())
        .collect();
    (0..day.len())
        .filter(|frame| day.at_or_before(day.second(*frame)) == Some(*frame))
        .find_map(|frame| {
            let held = day.strikes(frame);
            let missing = every.iter().find(|strike| !held.contains(strike))?;
            Some((day.second(frame), *missing))
        })
        .unwrap()
}

#[tokio::test]
async fn an_option_with_no_price_at_the_second_or_not_in_the_day_is_refused_and_says_why() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let body = json!({"date": SLID_DAY, "underlying": "NIFTY"});
    let reply = app.call(Method::POST, REPLAYS, &admin, Some(body)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    let day = oracle_of(date!(2026 - 08 - 31));
    let (second, strike) = off_axis(&day);
    let seek = json!({"action": "seek", "ts": second * 1_000});
    assert_eq!(control(&app, &admin, &id, seek).await.status, 200);
    let unpriced = order(&app, &admin, &id, option("CE", EXPIRY, strike, "buy", 1)).await;
    let rupees = strike / 100;
    let at = clock(second);
    let why = format!(
        "the {EXPIRY} {rupees} CE has no price at {at}: its strike is not on that second's frame"
    );
    assert_eq!(
        refusal(&unpriced, "order_refused"),
        ("no_price".to_string(), why)
    );
    let held = atm(&day, second);
    let later = order(
        &app,
        &admin,
        &id,
        option("PE", "2026-09-08", held, "buy", 1),
    )
    .await;
    let expires = "the day's chain expires on 2026-09-01, not on 2026-09-08".to_string();
    assert_eq!(
        refusal(&later, "order_refused"),
        ("not_in_day".to_string(), expires)
    );
    let nowhere = order(&app, &admin, &id, option("PE", EXPIRY, 100, "buy", 1)).await;
    let absent = "strike 1 is not on the day's chain".to_string();
    assert_eq!(
        refusal(&nowhere, "order_refused"),
        ("not_in_day".to_string(), absent)
    );
    let future = json!({"instrument": {"kind": "FUT", "expiry": EXPIRY}, "side": "buy", "lots": 1});
    let future = order(&app, &admin, &id, future).await;
    let none =
        "the replay's day holds no future: the archive has no INDICES_FnO file for 2026-08-31";
    assert_eq!(
        refusal(&future, "order_refused"),
        ("no_future".to_string(), none.to_string())
    );
    for (body, path) in [
        (option("CE", EXPIRY, held, "buy", 0), "lots"),
        (option("CE", EXPIRY, held, "buy", -2), "lots"),
        (option("CE", EXPIRY, held, "short", 1), "side"),
        (option("XX", EXPIRY, held, "buy", 1), "instrument.kind"),
        (option("CE", "soon", held, "buy", 1), "instrument.expiry"),
        (
            json!({"instrument": {"kind": "CE", "expiry": EXPIRY}, "side": "buy", "lots": 1}),
            "instrument.strike_paise",
        ),
    ] {
        let reply = order(&app, &admin, &id, body.clone()).await;
        assert_eq!(reply.status, 400, "{body}: {}", reply.text);
        assert_eq!(reply.body["error"]["code"], "validation_failed");
        assert_eq!(
            reply.body["error"]["details"][0]["path"], path,
            "{}",
            reply.text
        );
    }
    let read = book_of(&app, &admin, &id, "").await;
    assert_eq!(read.body["legs"], json!([]), "{}", read.text);
    assert_eq!(read.body["total_paise"], 0, "{}", read.text);
    let kept = refused_kept(second, strike, held);
    assert_eq!(read.body["refused"], kept, "{}", read.text);
    let state = app
        .call(Method::GET, &format!("{REPLAYS}/{id}"), &admin, None)
        .await;
    assert_eq!(state.body["book"]["refused"], kept, "{}", state.text);
    app.stop().await;
}

fn refused_kept(second: u64, strike: i64, held: i64) -> Value {
    let (ts, at) = (second * 1_000, clock(second));
    let rupees = strike / 100;
    let kept = |instrument: Value, code: &str, words: String| json!({"ts": ts, "instrument": instrument, "side": "buy", "lots": 1, "code": code, "words": words});
    let option = |kind: &str, expiry: &str, strike: i64| json!({"kind": kind, "expiry": expiry, "strike_paise": strike, "underlying": "NIFTY", "key": format!("OPT:NFO:NIFTY:{expiry}:{strike}:{kind}")});
    json!([
        kept(
            option("CE", EXPIRY, strike),
            "no_price",
            format!(
                "the {EXPIRY} {rupees} CE has no price at {at}: its strike is not on that second's frame"
            ),
        ),
        kept(
            option("PE", "2026-09-08", held),
            "not_in_day",
            "the day's chain expires on 2026-09-01, not on 2026-09-08".to_string(),
        ),
        kept(
            option("PE", EXPIRY, 100),
            "not_in_day",
            "strike 1 is not on the day's chain".to_string(),
        ),
        kept(
            json!({"kind": "FUT", "expiry": EXPIRY, "strike_paise": null, "underlying": "NIFTY", "key": format!("FUT:NFO:NIFTY:{EXPIRY}")}),
            "no_future",
            "the replay's day holds no future: the archive has no INDICES_FnO file for 2026-08-31"
                .to_string(),
        ),
    ])
}

#[tokio::test]
async fn an_exit_realises_its_lots_and_realised_plus_unrealised_is_the_total() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let day = oracle();
    let first = day.second(0);
    let strike = atm(&day, first);
    let price = |second| ltp(&day, second, Side::Call, strike).unwrap();
    let entry = price(first);
    let sold = order(&app, &admin, &id, option("CE", EXPIRY, strike, "sell", 2)).await;
    assert_eq!(sold.status, 200, "{}", sold.text);
    stepped(&app, &admin, &id, 2).await;
    let out = price(first + 2);
    let exit = order(&app, &admin, &id, option("CE", EXPIRY, strike, "buy", 1)).await;
    assert_eq!(exit.status, 200, "{}", exit.text);
    let realised = (entry - out) * NIFTY_LOT;
    let closed = json!([{"leg": 1, "lots": 1, "realised_paise": realised}]);
    assert_eq!(exit.body["closed"], closed, "{}", exit.text);
    assert_eq!(exit.body["opened_leg"], Value::Null);
    let state = stepped(&app, &admin, &id, 1).await;
    let now = price(first + 3);
    let book = &state["book"];
    let unrealised = (entry - now) * NIFTY_LOT;
    assert_eq!(book["legs"][0]["lots"], 1, "{book}");
    assert_eq!(book["legs"][0]["realised_paise"], realised, "{book}");
    assert_eq!(book["realised_paise"], realised, "{book}");
    assert_eq!(book["unrealised_paise"], unrealised, "{book}");
    assert_eq!(book["total_paise"], realised + unrealised, "{book}");
    assert_eq!(state["pnl"]["realised_paise"], realised, "{state}");
    let last = order(&app, &admin, &id, option("CE", EXPIRY, strike, "buy", 1)).await;
    assert_eq!(last.status, 200, "{}", last.text);
    let read = book_of(&app, &admin, &id, "").await.body;
    let both = realised + (entry - now) * NIFTY_LOT;
    assert_eq!(read["legs"][0]["lots"], 0, "{read}");
    assert_eq!(read["legs"][0]["mtm_paise"], 0, "{read}");
    assert_eq!(read["unrealised_paise"], 0, "{read}");
    assert_eq!(read["realised_paise"], both, "{read}");
    assert_eq!(read["total_paise"], both, "{read}");
    assert_eq!(read["legs"].as_array().unwrap().len(), 1, "{read}");
    app.stop().await;
}

#[tokio::test]
async fn a_replay_with_a_strategy_attached_refuses_an_order_and_has_no_book() {
    let work = archived().await;
    super::scans_seen(&work.app).await;
    let body = super::attached::attached_on(work.strategy, "2026-10-26");
    let reply = super::attached::post(&work.app, &work.owner, body).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap();
    let asked = option("CE", "2026-10-28", 2_500_000, "sell", 1);
    let refused = order(&work.app, &work.owner, id, asked).await;
    assert_eq!(
        refusal(&refused, "order_refused"),
        ("strategy_attached".to_string(), ATTACHED.to_string())
    );
    let read = book_of(&work.app, &work.owner, id, "").await;
    assert_eq!(refusal(&read, "book_refused").0, "strategy_attached");
    let state = work
        .app
        .call(Method::GET, &format!("{REPLAYS}/{id}"), &work.owner, None)
        .await;
    assert_eq!(state.body["book"], Value::Null, "{}", state.text);
    work.app.stop().await;
}

#[tokio::test]
async fn a_bare_replay_s_first_state_holds_an_empty_book() {
    let app = app_at(START).await;
    let admin = app.admin().await;
    let id = opened(&app, &admin).await;
    let read = book_of(&app, &admin, &id, "").await;
    assert_eq!(read.status, 200, "{}", read.text);
    let first = oracle().second(0) * 1_000;
    let empty = json!({
        "ts": first, "legs": [],
        "realised_paise": 0, "unrealised_paise": 0, "total_paise": 0,
        "refused": [], "charges": null,
    });
    assert_eq!(read.body, empty);
    let bad = book_of(&app, &admin, &id, "?format=csv").await;
    assert_eq!(bad.status, 400, "{}", bad.text);
    app.stop().await;
}
