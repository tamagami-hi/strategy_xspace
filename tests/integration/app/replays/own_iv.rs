use super::book::{option, order};
use super::candles::{id_of, open_candles};
use super::{REPLAYS, control};
use crate::app::TestApp;
use crate::expiry_afternoon;
use crate::market_candle_days::candle_app;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::clock::unix_second;
use time::macros::time;

const STRIKE: i64 = 2_500_000;
const HERE: usize = 100;
const ENTERED: &str =
    "insert into risk_free_rates (effective_from, rate_ppb, entered_by, entered_at)
     select '2019-01-01', 60000000, id, now() from users where role = 'admin' limit 1;
     insert into market_sessions (exchange, segment, open, close, effective_from, source, note)
     values ('NSE', 'fo', '09:15', '15:30', '2019-01-01', 'a test', 'a test');";

fn side_at<'a>(chain: &'a Value, strike: i64, side: &str) -> &'a Value {
    let rows = chain["strikes"].as_array().unwrap();
    let row = rows.iter().find(|row| row["strike_paise"] == strike);
    &row.unwrap()[side]
}

#[tokio::test]
async fn a_straddle_sold_at_this_second_has_earned_nothing_at_the_index_s_own_level() {
    let candles = tempfile::tempdir().unwrap();
    expiry_afternoon::write(candles.path());
    let held = candle_app(Some(candles.path())).await;
    let app: &TestApp = &held.app;
    sqlx::raw_sql(ENTERED).execute(&app.pool).await.unwrap();
    let day = expiry_afternoon::DAY.to_string();
    let id = id_of(&open_candles(&held, &day, "NIFTY").await);
    let three = unix_second(expiry_afternoon::DAY, time!(15:00)) * 1_000;
    let seek = json!({ "action": "seek", "ts": three });
    assert_eq!(control(app, &held.ann, &id, seek).await.status, 200);
    let get = async |path: String| {
        let path = format!("{REPLAYS}/{id}/{path}");
        let answer = app.call(Method::GET, &path, &held.ann, None).await;
        assert_eq!(answer.status, 200, "{}", answer.text);
        answer.body
    };
    let calls = [
        (STRIKE, "CE"),
        (STRIKE, "PE"),
        (expiry_afternoon::DEEP, "CE"),
    ];
    for (strike, side) in calls {
        let sale = order(app, &held.ann, &id, option(side, &day, strike, "sell", 1)).await;
        assert_eq!(sale.status, 200, "{}", sale.text);
    }
    let straddle = get("payoff?include=1,2".to_string()).await;
    assert_eq!(straddle["spot_paise"][HERE], expiry_afternoon::LEVEL);
    assert_eq!(straddle["t0_pnl_paise"][HERE], 0, "{straddle}");
    assert!(straddle["expiry_pnl_paise"][HERE].as_i64() > Some(0));
    let chain = get(format!("chain?ts={three}")).await;
    let all = get("payoff".to_string()).await;
    let shown = [
        ("ce", STRIKE),
        ("pe", STRIKE),
        ("ce", expiry_afternoon::DEEP),
    ];
    for (leg, (side, strike)) in all["legs"].as_array().unwrap().iter().zip(shown) {
        let cell = side_at(&chain, strike, side);
        assert!(cell["iv"].as_f64() > Some(0.1), "{cell}");
        assert_eq!(leg["iv"], cell["iv"], "{leg} {cell}");
        assert_eq!(leg["iv_other_side"], cell["iv_other_side"], "{leg} {cell}");
        assert_eq!(cell["iv_other_side"], strike == expiry_afternoon::DEEP);
    }
    let line = get("series?of=atm_iv".to_string()).await;
    let ivs = ["ce", "pe"].map(|side| side_at(&chain, STRIKE, side)["iv"].as_f64().unwrap());
    let at_the_money = (ivs[0] + ivs[1]) / 2.0;
    let told = line["value"][expiry_afternoon::MINUTE].as_f64().unwrap() / 10_000.0;
    assert!((told - at_the_money).abs() < 1e-4, "{told} {at_the_money}");
    held.app.stop().await;
}
