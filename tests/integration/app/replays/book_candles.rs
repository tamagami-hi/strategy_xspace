use super::book::{NIFTY_LOT, clock, option, order};
use super::candles::{day_of, id_of, open_candles};
use super::control;
use crate::app::{Auth, Reply, TestApp};
use crate::market_candle_days::{candle_app, candle_root};
use serde_json::json;
use ssp_core::archive::chain::columns::Side;
use ssp_core::candles::replay_day::CandleReplayDay;
use ssp_core::view::atm::atm_of;
use time::macros::date;

const MINUTE: u64 = 60;
const MID_MINUTE: u64 = 30;
const FRAME: usize = 3;

fn close(day: &CandleReplayDay, frame: usize, position: usize) -> i64 {
    let cell = day.leg(frame, Side::Call, position).unwrap();
    cell.close().unwrap()
}

#[tokio::test]
async fn on_a_candle_day_an_order_fills_at_the_minute_s_close() {
    let held = candle_app(Some(&candle_root())).await;
    let oracle = day_of("NIFTY", date!(2026 - 10 - 29));
    let id = id_of(&open_candles(&held, "2026-10-29", "NIFTY").await);
    let app = &held.app;
    let second = oracle.second(FRAME) + MID_MINUTE;
    assert_eq!(oracle.closed_by(second), Some(FRAME));
    let seek = json!({"action": "seek", "ts": second * 1_000});
    assert_eq!(control(app, &held.ann, &id, seek).await.status, 200);
    let strikes = oracle.strikes();
    let spot = oracle.spot(FRAME).close().unwrap();
    let position = atm_of(strikes, spot).unwrap();
    let strike = strikes[position];
    let entry = close(&oracle, FRAME, position);
    let expiry = oracle.expiry().unwrap().to_string();
    let bought = order(app, &held.ann, &id, option("CE", &expiry, strike, "buy", 1)).await;
    assert_eq!(bought.status, 200, "{}", bought.text);
    assert_eq!(bought.body["price_paise"], entry, "{}", bought.text);
    assert_eq!(bought.body["ts"], second * 1_000);
    assert_eq!(bought.body["price_ts"], oracle.second(FRAME) * 1_000);
    assert_eq!(bought.body["price_age_seconds"], MID_MINUTE);
    let warned = format!(
        "the price is {MID_MINUTE} s old, from {}, more than 5 s before the order",
        clock(oracle.second(FRAME))
    );
    assert_eq!(bought.body["price_warning"], json!(warned));
    assert_eq!(bought.body["quantity"], NIFTY_LOT);
    assert_eq!(
        bought.body["key"],
        json!(format!("OPT:NFO:NIFTY:{expiry}:{strike}:CE"))
    );
    let step = json!({"action": "step", "seconds": MINUTE});
    let moved = control(app, &held.ann, &id, step).await;
    assert_eq!(moved.status, 200, "{}", moved.text);
    let now = close(&oracle, FRAME + 1, position);
    let leg = &moved.body["state"]["book"]["legs"][0];
    assert_eq!(leg["ltp_paise"], now, "{leg}");
    assert_eq!(leg["mtm_paise"], (now - entry) * NIFTY_LOT, "{leg}");
    held.app.stop().await;
}

pub(super) const RATE: &str = "insert into risk_free_rates (effective_from, rate_ppb, entered_by, entered_at) \
     select '2026-01-01', 55000000, id, now() from users where role = 'admin' limit 1";

#[tokio::test]
async fn on_a_candle_day_the_payoff_prices_at_fyers_iv_and_the_minute_s_spot() {
    let held = candle_app(Some(&candle_root())).await;
    sqlx::query(RATE).execute(&held.app.pool).await.unwrap();
    let oracle = day_of("NIFTY", date!(2026 - 10 - 29));
    let id = id_of(&open_candles(&held, "2026-10-29", "NIFTY").await);
    let app = &held.app;
    let second = oracle.second(FRAME) + MID_MINUTE;
    let seek = json!({"action": "seek", "ts": second * 1_000});
    assert_eq!(control(app, &held.ann, &id, seek).await.status, 200);
    let strikes = oracle.strikes();
    let spot = oracle.spot(FRAME).close().unwrap();
    let position = atm_of(strikes, spot).unwrap();
    let (strike, entry) = (strikes[position], close(&oracle, FRAME, position));
    let expiry = oracle.expiry().unwrap().to_string();
    let bought = order(app, &held.ann, &id, option("CE", &expiry, strike, "buy", 1)).await;
    assert_eq!(bought.status, 200, "{}", bought.text);
    let path = format!("/api/v1/replays/{id}/payoff");
    let answer = app.call(reqwest::Method::GET, &path, &held.ann, None).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    let answer = answer.body;
    assert_eq!(
        answer["priced_ts"],
        oracle.second(FRAME) * 1_000,
        "{answer}"
    );
    assert_eq!(answer["spot_paise"][100], spot, "{answer}");
    assert_eq!(
        answer["breakevens_paise"],
        json!([strike + entry]),
        "{answer}"
    );
    assert_eq!(answer["max_loss_paise"], -entry * NIFTY_LOT, "{answer}");
    assert_eq!(answer["max_profit_unbounded"], true, "{answer}");
    assert!(
        answer["basis"]["iv_from"]
            .as_str()
            .unwrap()
            .contains("FYERS"),
        "{answer}"
    );
    assert!(answer["basis"]["forward_from"].is_string(), "{answer}");
    let leg = &answer["legs"][0];
    match oracle.leg(FRAME, Side::Call, position).unwrap().iv() {
        Some(iv) => {
            assert!(
                (leg["iv"].as_f64().unwrap() - iv / 100.0).abs() < 1e-12,
                "{answer}"
            );
            assert!(leg["greeks"]["delta"].as_f64().unwrap() > 0.0, "{answer}");
        }
        None => assert_eq!(leg["unknown"]["code"], "fyers_none", "{answer}"),
    }
    held.app.stop().await;
}

async fn payoff_at(app: &TestApp, auth: &Auth, id: &str, query: String) -> Reply {
    let path = format!("/api/v1/replays/{id}/payoff{query}");
    app.call(reqwest::Method::GET, &path, auth, None).await
}

#[tokio::test]
async fn after_seeking_back_the_payoff_neither_prices_nor_names_a_leg_placed_later() {
    let held = candle_app(Some(&candle_root())).await;
    let oracle = day_of("NIFTY", date!(2026 - 10 - 29));
    let id = id_of(&open_candles(&held, "2026-10-29", "NIFTY").await);
    let app = &held.app;
    let (earlier, second) = (oracle.second(FRAME - 1), oracle.second(FRAME) + MID_MINUTE);
    let seek = json!({"action": "seek", "ts": second * 1_000});
    assert_eq!(control(app, &held.ann, &id, seek).await.status, 200);
    let strikes = oracle.strikes();
    let spot = oracle.spot(FRAME).close().unwrap();
    let strike = strikes[atm_of(strikes, spot).unwrap()];
    let expiry = oracle.expiry().unwrap().to_string();
    let bought = order(app, &held.ann, &id, option("CE", &expiry, strike, "buy", 1)).await;
    assert_eq!(bought.status, 200, "{}", bought.text);
    let payoff = |query: String| payoff_at(app, &held.ann, &id, query);
    let before = payoff(format!("?ts={}", earlier * 1_000)).await;
    assert_eq!(before.status, 200, "{}", before.text);
    assert_eq!(before.body["left_out"][0]["leg"], 1, "{}", before.text);
    let back = json!({"action": "seek", "ts": earlier * 1_000});
    assert_eq!(control(app, &held.ann, &id, back).await.status, 200);
    let sought = payoff(String::new()).await;
    assert_eq!(sought.status, 200, "{}", sought.text);
    assert_eq!(sought.body["legs"], json!([]), "{}", sought.text);
    assert_eq!(sought.body["left_out"], json!([]), "{}", sought.text);
    assert_eq!(sought.body["unknown"]["code"], "no_legs", "{}", sought.text);
    let included = payoff("?include=1".to_string()).await;
    assert_eq!(included.status, 400, "{}", included.text);
    assert_eq!(included.body["error"]["details"][0]["path"], "include");
    held.app.stop().await;
}

#[tokio::test]
async fn from_september_a_leg_fyers_gave_no_iv_takes_the_chain_s_computed_iv() {
    let held = candle_app(Some(&candle_root())).await;
    sqlx::query(RATE).execute(&held.app.pool).await.unwrap();
    let oracle = day_of("NIFTY", date!(2026 - 10 - 29));
    let id = id_of(&open_candles(&held, "2026-10-29", "NIFTY").await);
    let app = &held.app;
    let second = oracle.second(FRAME) + MID_MINUTE;
    let seek = json!({"action": "seek", "ts": second * 1_000});
    assert_eq!(control(app, &held.ann, &id, seek).await.status, 200);
    let position = oracle.strikes().len() - 1;
    let cell = oracle.leg(FRAME, Side::Call, position).unwrap();
    assert_eq!((cell.iv(), cell.delta()), (None, None));
    let (strike, expiry) = (oracle.strikes()[position], oracle.expiry().unwrap());
    let call = option("CE", &expiry.to_string(), strike, "buy", 1);
    assert_eq!(order(app, &held.ann, &id, call).await.status, 200);
    let answer = payoff_at(app, &held.ann, &id, String::new()).await;
    assert_eq!(answer.status, 200, "{}", answer.text);
    let leg = &answer.body["legs"][0];
    assert_eq!(leg["iv_computed"], true, "{}", answer.text);
    let from = answer.body["basis"]["iv_from"].as_str().unwrap();
    assert!(from.contains("Black-76"), "{from}");
    assert!(
        leg["greeks"]["delta"].as_f64().unwrap() > 0.0,
        "{}",
        answer.text
    );
    let path = format!("/api/v1/replays/{id}/chain?ts={}", second * 1_000);
    let chain = app.call(reqwest::Method::GET, &path, &held.ann, None).await;
    let side = &chain.body["strikes"][position]["ce"];
    assert_eq!(side["iv_computed"], true, "{}", chain.text);
    assert_eq!(leg["iv"], side["iv"], "{} {}", answer.text, chain.text);
    held.app.stop().await;
}
