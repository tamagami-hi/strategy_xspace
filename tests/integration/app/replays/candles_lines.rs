use super::REPLAYS;
use super::candles::{id_of, open_candles};
use crate::app::Reply;
use crate::market_candle_days::{CandleApp, candle_app, candle_root};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::Side;
use ssp_core::greeks::{MS_PER_YEAR, implied_volatility};
use time::macros::datetime;

const WIDE: &str = "2024-03-28";
const OVERLAP: &str = "2026-10-29";
const ATM_BEFORE: i64 = 7_250_000;
const ATM_AFTER: i64 = 7_260_000;
const AT_THE_MONEY: i64 = 2_420_000;
const NO_CALL_AT_MINUTE_TWO: i64 = 2_410_000;
const STRIKE_CHANGE: usize = 50;
const TOLERANCE: f64 = 1e-6;
const RATE_PPB: f64 = 55_000_000.0;
const HUNDREDTHS_OF_A_PERCENT: f64 = 10_000.0;
const RATE: &str = "insert into risk_free_rates (effective_from, rate_ppb, entered_by, entered_at) \
     select '2026-01-01', 55000000, id, now() from users where role = 'admin' limit 1";

async fn get(held: &CandleApp, path: &str) -> Reply {
    held.app.call(Method::GET, path, &held.ann, None).await
}

async fn line(held: &CandleApp, id: &str, query: &str) -> Value {
    let reply = get(held, &format!("{REPLAYS}/{id}/series?{query}")).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body
}

fn at(answer: &Value, frame: usize) -> f64 {
    answer["value"][frame].as_f64().unwrap()
}

fn wide_straddle(strike_steps_above: i64, minute: i64) -> (f64, f64) {
    let call = 50_040 + (-strike_steps_above).max(0) * 10_000 + (minute % 50) * 20;
    let put = 50_040 + strike_steps_above.max(0) * 10_000 + (minute % 50) * 20;
    let volume = 20 * (1 + (minute + 50 + strike_steps_above) % 9);
    ((call + put) as f64, volume as f64)
}

fn worked(minutes: impl Iterator<Item = (f64, f64)>) -> f64 {
    let (weighted, weight) = minutes.fold((0.0, 0.0), |(sum, total), (price, volume)| {
        (sum + price * volume, total + volume)
    });
    weighted / weight
}

#[tokio::test]
async fn a_strikes_straddle_vwap_on_a_candle_day_is_worked_from_its_minute_bars_after_its_first() {
    let held = candle_app(Some(&candle_root())).await;
    let id = id_of(&open_candles(&held, WIDE, "SENSEX").await);
    let query = format!("of=straddle_vwap&strike_paise={ATM_BEFORE}");
    let answer = line(&held, &id, &query).await;
    let by_hand = (100_120.0 * 140.0 + 100_160.0 * 160.0) / 300.0;
    assert_eq!(answer["value"][0], Value::Null, "{answer}");
    assert!((at(&answer, 1) - 100_120.0).abs() < TOLERANCE, "{answer}");
    assert!((at(&answer, 2) - by_hand).abs() < TOLERANCE, "{answer}");
    let to_frame = |last: i64| worked((1..=last).map(|minute| wide_straddle(0, minute)));
    assert!((at(&answer, 120) - to_frame(120)).abs() < TOLERANCE);
    assert_eq!(answer["worked_from"], "minutes", "{answer}");
    assert_eq!(answer["source"], "candles", "{answer}");
    assert_eq!(answer["step_seconds"], 60, "{answer}");
    let first = datetime!(2024-03-28 09:16:00 +05:30).unix_timestamp() as u64 * 1_000;
    assert_eq!(answer["from_ts"], json!(first), "{answer}");
    held.app.stop().await;
}

#[tokio::test]
async fn the_atm_straddle_vwap_carries_its_total_across_a_strike_change() {
    let held = candle_app(Some(&candle_root())).await;
    let id = id_of(&open_candles(&held, WIDE, "SENSEX").await);
    let atm = line(&held, &id, "of=atm_straddle_vwap").await;
    let before = (1..STRIKE_CHANGE as i64).map(|minute| wide_straddle(0, minute));
    let carried = worked(before.chain([wide_straddle(1, STRIKE_CHANGE as i64)]));
    assert!(
        (at(&atm, STRIKE_CHANGE) - carried).abs() < TOLERANCE,
        "{}",
        atm["value"][STRIKE_CHANGE]
    );
    let after = format!("of=straddle_vwap&strike_paise={ATM_AFTER}");
    let after = line(&held, &id, &after).await;
    assert!((at(&after, STRIKE_CHANGE) - carried).abs() > 1.0);
    assert_eq!(atm["worked_from"], "minutes", "{atm}");
    held.app.stop().await;
}

fn black_76_at(answer: &Value, frame: usize, minute: i64) -> i64 {
    let close_ms =
        answer["from_ts"].as_u64().unwrap() + answer["after"][frame].as_u64().unwrap() * 1_000;
    let expiry_ms = datetime!(2026-11-03 15:30:00 +05:30).unix_timestamp() as u64 * 1_000;
    let years = (expiry_ms - close_ms) as f64 / MS_PER_YEAR;
    let rate = RATE_PPB / 1e9;
    let (call, put) = (5_040 + 10 * minute, 5_040 - 10 * minute);
    let forward = AT_THE_MONEY as f64 + (rate * years).exp() * (call - put) as f64;
    let iv = implied_volatility(
        Side::Call,
        forward / 100.0,
        AT_THE_MONEY as f64 / 100.0,
        years,
        rate,
        call as f64 / 100.0,
    );
    (iv.unwrap() * HUNDREDTHS_OF_A_PERCENT).round() as i64
}

#[tokio::test]
async fn an_iv_point_on_a_candle_day_is_black_76_at_that_close() {
    let held = candle_app(Some(&candle_root())).await;
    sqlx::query(RATE).execute(&held.app.pool).await.unwrap();
    let id = id_of(&open_candles(&held, OVERLAP, "NIFTY").await);
    let call = line(&held, &id, &format!("of=ce_iv&strike_paise={AT_THE_MONEY}")).await;
    for (frame, minute) in [(0, 0), (3, 3)] {
        assert_eq!(
            call["value"][frame],
            json!(black_76_at(&call, frame, minute)),
            "{call}"
        );
        assert_eq!(call["unknown"][frame], Value::Null, "{call}");
    }
    assert_eq!(call["worked_from"], "minutes", "{call}");
    assert_eq!(call["source"], "candles", "{call}");
    let query = format!("of=ce_iv&strike_paise={NO_CALL_AT_MINUTE_TWO}");
    let missing = line(&held, &id, &query).await;
    assert_eq!(missing["value"][2], Value::Null, "{missing}");
    assert_eq!(missing["unknown"][2], "no_quote", "{missing}");
    let atm = line(&held, &id, "of=atm_iv").await;
    assert_eq!(atm["strike"][0], json!(AT_THE_MONEY), "{atm}");
    assert!(atm["value"][0].is_i64(), "{atm}");
    held.app.stop().await;
}

#[tokio::test]
async fn without_a_rate_in_force_a_candle_days_iv_is_unknown_and_says_so() {
    let held = candle_app(Some(&candle_root())).await;
    let id = id_of(&open_candles(&held, OVERLAP, "NIFTY").await);
    let call = line(&held, &id, &format!("of=pe_iv&strike_paise={AT_THE_MONEY}")).await;
    assert_eq!(call["value"][0], Value::Null, "{call}");
    assert_eq!(call["unknown"][0], "no_risk_free_rate", "{call}");
    held.app.stop().await;
}

#[tokio::test]
async fn a_per_second_days_lines_are_not_said_to_be_worked_from_minutes() {
    let held = candle_app(Some(&candle_root())).await;
    sqlx::query(RATE).execute(&held.app.pool).await.unwrap();
    let body = json!({"date": OVERLAP, "underlying": "NIFTY"});
    let reply = held
        .app
        .call(Method::POST, REPLAYS, &held.ann, Some(body))
        .await;
    let id = id_of(&reply);
    for of in ["atm_straddle_vwap", "atm_iv"] {
        let answer = line(&held, &id, &format!("of={of}")).await;
        assert!(answer.get("worked_from").is_none(), "{answer}");
        assert!(answer.get("source").is_none(), "{answer}");
        assert!(answer.get("unknown").is_none(), "{answer}");
    }
    held.app.stop().await;
}
