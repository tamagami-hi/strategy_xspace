use super::book::{option, order};
use super::candles::{day_of, id_of, open_candles};
use super::{REPLAYS, control};
use crate::market_candle_days::{candle_app, candle_root};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::Side;
use ssp_core::candles::frame::Cell;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::view::atm::atm_of;
use time::macros::date;

struct Straddled {
    frame: usize,
    position: usize,
    entry: i64,
    minute: Cell,
}

fn call(day: &CandleReplayDay, frame: usize, position: usize) -> Option<Cell> {
    day.leg(frame, Side::Call, position)
}

fn straddled(day: &CandleReplayDay) -> Straddled {
    (1..day.len())
        .find_map(|frame| {
            let spot = day.spot(frame - 1).close()?;
            let position = atm_of(day.strikes(), spot).ok()?;
            let entry = call(day, frame - 1, position)?.close()?;
            let minute = call(day, frame, position)?;
            let (open, high, low) = (minute.open()?, minute.high()?, minute.low()?);
            let both = high > entry && low < entry && open > low && open < high;
            both.then_some(Straddled {
                frame,
                position,
                entry,
                minute,
            })
        })
        .unwrap()
}

fn points(value: i64) -> Value {
    json!({ "type": "points", "value_paise": value })
}

fn at_or_null(hit: bool, second: u64) -> Value {
    if hit {
        json!(second * 1_000)
    } else {
        Value::Null
    }
}

#[tokio::test]
async fn a_candle_minute_reaching_both_levels_exits_on_the_stop_beside_its_close_reading() {
    let held = candle_app(Some(&candle_root())).await;
    let oracle = day_of("NIFTY", date!(2026 - 10 - 29));
    let id = id_of(&open_candles(&held, "2026-10-29", "NIFTY").await);
    let app = &held.app;
    let found = straddled(&oracle);
    let placed = oracle.second(found.frame - 1);
    let seek = json!({ "action": "seek", "ts": placed * 1_000 });
    assert_eq!(control(app, &held.ann, &id, seek).await.status, 200);
    let (strike, expiry) = (
        oracle.strikes()[found.position],
        oracle.expiry().unwrap().to_string(),
    );
    let sold = order(
        app,
        &held.ann,
        &id,
        option("CE", &expiry, strike, "sell", 1),
    )
    .await;
    assert_eq!(sold.body["price_paise"], found.entry, "{}", sold.text);
    let (high, low, close) = (
        found.minute.high().unwrap(),
        found.minute.low().unwrap(),
        found.minute.close().unwrap(),
    );
    let rules = json!({
        "risk": { "stop_loss": points(high - found.entry), "target": points(found.entry - low), "check_on": { "type": "ltp" } }
    });
    let path = format!("{REPLAYS}/{id}/legs/1/risk");
    let saved = app.call(Method::PUT, &path, &held.ann, Some(rules)).await;
    assert_eq!(saved.status, 200, "{}", saved.text);
    let minute = oracle.second(found.frame);
    let step = json!({ "action": "seek", "ts": (minute + 60) * 1_000 });
    let moved = control(app, &held.ann, &id, step).await;
    let leg = &moved.body["state"]["book"]["legs"][0];
    assert_eq!(leg["exits"][0]["reason"], "stop", "{leg}");
    assert_eq!(leg["exits"][0]["ts"], (minute + 1) * 1_000, "{leg}");
    assert_eq!(leg["exits"][0]["price_paise"], close, "{leg}");
    let readings = &leg["readings"];
    assert_eq!(readings["stop"]["acted_ts"], minute * 1_000, "{readings}");
    assert_eq!(readings["target"]["acted_ts"], Value::Null, "{readings}");
    assert_eq!(
        readings["stop"]["close_ts"],
        at_or_null(close >= high, minute),
        "{readings}"
    );
    assert_eq!(
        readings["target"]["close_ts"],
        at_or_null(close <= low, minute),
        "{readings}"
    );
    held.app.stop().await;
}
