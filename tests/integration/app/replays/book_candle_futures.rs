use super::book::{NIFTY_LOT, book_of, order, refusal};
use super::candles::{id_of, open_candles};
use super::control;
use crate::app::{Auth, TestApp};
use crate::market_candle_days::{candle_app, candle_root};
use serde_json::{Value, json};
use ssp_core::clock::unix_second;
use time::macros::{date, time};

const DAY: &str = "2026-10-29";
const NEAR: &str = "2026-11-24";
const MID: &str = "2026-12-29";
const MILLIS: u64 = 1_000;
const MINUTE: u64 = 60;
const NEAR_OPEN: i64 = 2_431_000;
const MID_OPEN: i64 = 2_446_000;
const STEP: i64 = 400;
const CLOSE: i64 = 40;

fn future(expiry: &str, side: &str, lots: i64) -> Value {
    json!({"instrument": {"kind": "FUT", "expiry": expiry}, "side": side, "lots": lots})
}

fn close_of(opening: i64, minute: i64) -> i64 {
    opening + STEP * minute + CLOSE
}

fn closed_at(minute: u64) -> u64 {
    unix_second(date!(2026 - 10 - 29), time!(09:15)) + (minute + 1) * MINUTE
}

async fn seek(app: &TestApp, auth: &Auth, id: &str, second: u64) -> Value {
    let body = json!({"action": "seek", "ts": second * MILLIS});
    let reply = control(app, auth, id, body).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body["state"].clone()
}

#[tokio::test]
async fn a_candle_day_s_future_fills_at_the_close_of_the_last_minute_its_futures_file_closed() {
    let held = candle_app(Some(&candle_root())).await;
    let (app, ann) = (&held.app, &held.ann);
    let id = id_of(&open_candles(&held, DAY, "NIFTY").await);
    let bought = order(app, ann, &id, future(NEAR, "buy", 1)).await;
    assert_eq!(bought.status, 200, "{}", bought.text);
    let entry = close_of(NEAR_OPEN, 0);
    assert_eq!(bought.body["price_paise"], entry, "{}", bought.text);
    assert_eq!(bought.body["ts"], closed_at(0) * MILLIS);
    assert_eq!(bought.body["price_ts"], closed_at(0) * MILLIS);
    assert_eq!(bought.body["quantity"], NIFTY_LOT);
    assert_eq!(bought.body["instrument"]["kind"], "FUT");
    let state = seek(app, ann, &id, closed_at(2) + 30).await;
    let now = close_of(NEAR_OPEN, 2);
    let leg = &state["book"]["legs"][0];
    assert_eq!(leg["ltp_paise"], now, "{state}");
    assert_eq!(leg["mtm_paise"], (now - entry) * NIFTY_LOT, "{state}");
    let sold = order(app, ann, &id, future(MID, "sell", 2)).await;
    assert_eq!(sold.status, 200, "{}", sold.text);
    assert_eq!(
        sold.body["price_paise"],
        close_of(MID_OPEN, 2),
        "{}",
        sold.text
    );
    assert_eq!(sold.body["price_ts"], closed_at(2) * MILLIS);
    assert_eq!(sold.body["quantity"], 2 * NIFTY_LOT);
    seek(app, ann, &id, closed_at(3) + 10).await;
    let untraded = order(app, ann, &id, future(MID, "buy", 1)).await;
    let words = "the 2026-12-29 FUT has no last traded price at 09:19:10";
    assert_eq!(
        refusal(&untraded, "order_refused"),
        ("no_price".to_string(), words.to_string())
    );
    let elsewhere = order(app, ann, &id, future("2026-10-27", "buy", 1)).await;
    let words = "the day's futures expire on 2026-11-24 and 2026-12-29, not on 2026-10-27";
    assert_eq!(
        refusal(&elsewhere, "order_refused"),
        ("not_in_day".to_string(), words.to_string())
    );
    let read = book_of(app, ann, &id, "").await;
    assert_eq!(
        read.body["legs"].as_array().unwrap().len(),
        2,
        "{}",
        read.text
    );
    held.app.stop().await;
}

#[tokio::test]
async fn a_candle_day_with_no_futures_file_refuses_a_future_and_names_the_file() {
    let held = candle_app(Some(&candle_root())).await;
    let id = id_of(&open_candles(&held, "2018-03-01", "NIFTY").await);
    let refused = order(&held.app, &held.ann, &id, future("2018-03-28", "buy", 1)).await;
    let words = "the replay's day holds no future: the day has no futures file, \
                 1MIN/FUTURES/NSE/NIFTY/2018/2018-03-01.bin.zst";
    assert_eq!(
        refusal(&refused, "order_refused"),
        ("no_future".to_string(), words.to_string())
    );
    held.app.stop().await;
}
