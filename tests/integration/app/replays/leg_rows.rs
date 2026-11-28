use crate::app::{Auth, TestApp};
use crate::archive::fixtures;
use crate::market_data::signed_in;
use crate::store_jobs::{ask, dates, settled, storage, stored_with};
use reqwest::Method;
use serde_json::Value;
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::chain::day::DayColumns;
use ssp_core::archive::layout::Underlying;
use time::macros::{date, datetime};

const EXPIRY_DAY: &str = "2026-09-01";
const LEAVES: i64 = 2_450_000;
const SECOND: u64 = 1_000;

fn on_the_axis() -> (Vec<u64>, usize) {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let ltp = [Column::Price(PriceField::Ltp)];
    let day = DayColumns::open(&fixtures(), nifty, date!(2026 - 09 - 01), &ltp).unwrap();
    let held = (0..day.len()).filter(|frame| day.strikes(*frame).contains(&LEAVES));
    (held.map(|frame| day.second(frame)).collect(), day.len())
}

async fn security(app: &TestApp, auth: &Auth) -> u64 {
    let open = datetime!(2026-09-01 09:15:00.999 +05:30).unix_timestamp_nanos() / 1_000_000;
    let path = format!("/api/v1/market/chain?underlying=NIFTY&ts={open}");
    let chain = app.call(Method::GET, &path, auth, None).await;
    assert_eq!(chain.status, 200, "{}", chain.text);
    let rows = chain.body["strikes"].as_array().unwrap();
    let row = rows
        .iter()
        .find(|row| row["strike_paise"] == LEAVES)
        .unwrap();
    row["ce"]["security_id"].as_u64().unwrap()
}

async fn seconds_served(app: &TestApp, auth: &Auth) -> Vec<u64> {
    let id = security(app, auth).await;
    let path =
        format!("/api/v1/market/series?security_id={id}&date={EXPIRY_DAY}&fields=ltp,volume");
    let reply = app.call(Method::GET, &path, auth, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let rows = reply.body["rows"].as_array().unwrap();
    for row in rows {
        assert!(
            row["volume"].is_u64(),
            "every row's volume is a number: {row}"
        );
    }
    rows.iter()
        .map(|row| row["ts"].as_u64().unwrap() / SECOND)
        .collect()
}

fn expected() -> Vec<u64> {
    let (held, frames) = on_the_axis();
    assert!(
        !held.is_empty() && held.len() < frames,
        "24,500 leaves the axis on the fixture day"
    );
    held
}

#[tokio::test]
async fn a_legs_market_series_has_a_row_only_where_its_strike_is_on_the_frames_axis() {
    let (app, auth) = signed_in().await;
    assert_eq!(seconds_served(&app, &auth).await, expected());
    app.stop().await;
}

#[tokio::test]
async fn the_store_serves_a_leg_only_where_its_strike_is_on_the_frames_axis_too() {
    let work = stored_with(Some("1")).await;
    settled(&work.app).await;
    let asked = ask(&work.app, &work.admin, EXPIRY_DAY, EXPIRY_DAY).await;
    assert!(asked.status < 300, "{}", asked.text);
    settled(&work.app).await;
    let stored = dates(&storage(&work.app, &work.admin).await);
    assert!(stored.contains(&EXPIRY_DAY.to_string()), "{stored:?}");
    let served: Value = seconds_served(&work.app, &work.admin).await.into();
    assert_eq!(served, Value::from(expected()));
    work.app.stop().await;
}
