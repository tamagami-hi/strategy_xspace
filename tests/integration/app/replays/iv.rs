use super::REPLAYS;
use crate::app::{Auth, Reply, TestApp};
use crate::archive::{PRICED_DAY, archive_copy, write_priced_day};
use crate::market_data::signed_in;
use crate::store_jobs::settled;
use reqwest::Method;
use serde_json::{Value, json};
use tempfile::TempDir;

const TRUSTED_DAY: &str = "2026-10-29";
const PRICED_SIGMA: i64 = 1_200;
const SIGMA_REACH: i64 = 5;
const HUNDREDTHS_OF_A_PERCENT: f64 = 10_000.0;
const RATE: &str = "insert into risk_free_rates (effective_from, rate_ppb, entered_by, entered_at) \
     select '2026-01-01', 55000000, id, now() from users where role = 'admin' limit 1";

async fn priced() -> (TestApp, Auth, TempDir) {
    let archive = archive_copy();
    write_priced_day(archive.path());
    let root = archive.path().to_str().unwrap();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(root))]).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    settled(&app).await;
    (app, ann, archive)
}

async fn opened(app: &TestApp, auth: &Auth) -> (String, Value) {
    opened_on(app, auth, TRUSTED_DAY).await
}

async fn opened_on(app: &TestApp, auth: &Auth, date: &str) -> (String, Value) {
    let body = json!({"date": date, "underlying": "NIFTY"});
    let reply = app.call(Method::POST, REPLAYS, auth, Some(body)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    (id, reply.body)
}

async fn series(app: &TestApp, auth: &Auth, id: &str, query: &str) -> Reply {
    let path = format!("{REPLAYS}/{id}/series?{query}");
    app.call(Method::GET, &path, auth, None).await
}

async fn chain_by(app: &TestApp, auth: &Auth, ts: u64) -> Value {
    let path = format!("/api/v1/market/chain?underlying=NIFTY&ts={}", ts + 999);
    let reply = app.call(Method::GET, &path, auth, None).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body
}

fn row(chain: &Value, strike: i64) -> &Value {
    let rows = chain["strikes"].as_array().unwrap();
    rows.iter()
        .find(|row| row["strike_paise"] == strike)
        .unwrap()
}

fn scaled(iv: &Value) -> Value {
    iv.as_f64().map_or(Value::Null, |iv| {
        json!((iv * HUNDREDTHS_OF_A_PERCENT).round() as i64)
    })
}

fn atm_of(chain: &Value) -> i64 {
    let spot = chain["spot_paise"].as_i64().unwrap();
    let rows = chain["strikes"].as_array().unwrap();
    let strikes = rows.iter().map(|row| row["strike_paise"].as_i64().unwrap());
    strikes
        .min_by_key(|strike| ((strike - spot).abs(), *strike))
        .unwrap()
}

fn seconds(reply: &Reply) -> Vec<(usize, u64)> {
    let from = reply.body["from_ts"].as_u64().unwrap();
    let after = reply.body["after"].as_array().unwrap();
    let last = after.len() - 1;
    [0, last / 2, last]
        .into_iter()
        .map(|at| (at, from + after[at].as_u64().unwrap() * 1_000))
        .collect()
}

fn near_the_priced_sigma(value: &Value) -> bool {
    value
        .as_i64()
        .is_some_and(|iv| (iv - PRICED_SIGMA).abs() <= SIGMA_REACH)
}

#[tokio::test]
async fn a_strikes_iv_is_the_chain_routes_iv_at_each_second() {
    let (app, auth, _archive) = priced().await;
    sqlx::query(RATE).execute(&app.pool).await.unwrap();
    let (id, replay) = opened_on(&app, &auth, &PRICED_DAY.to_string()).await;
    let first = replay["grid"]["first_ts"].as_u64().unwrap();
    let strike = atm_of(&chain_by(&app, &auth, first).await);
    for (of, side) in [("ce_iv", "ce"), ("pe_iv", "pe")] {
        let reply = series(&app, &auth, &id, &format!("of={of}&strike_paise={strike}")).await;
        assert_eq!(reply.status, 200, "{}", reply.text);
        let values = reply.body["value"].as_array().unwrap();
        assert!(
            near_the_priced_sigma(&values[0]),
            "{of} is the priced 12%: {}",
            reply.text
        );
        for (at, ts) in seconds(&reply) {
            let chain = chain_by(&app, &auth, ts).await;
            assert_eq!(
                values[at],
                scaled(&row(&chain, strike)[side]["iv"]),
                "{of} at {ts}"
            );
        }
    }
    app.stop().await;
}

#[tokio::test]
async fn the_atm_iv_is_the_mean_of_the_atm_strikes_two_ivs_and_names_its_strike() {
    let (app, auth, _archive) = priced().await;
    sqlx::query(RATE).execute(&app.pool).await.unwrap();
    let (id, _) = opened_on(&app, &auth, &PRICED_DAY.to_string()).await;
    let reply = series(&app, &auth, &id, "of=atm_iv").await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let values = reply.body["value"].as_array().unwrap();
    let named = reply.body["strike"].as_array().unwrap();
    assert_eq!(named.len(), values.len());
    assert!(
        near_the_priced_sigma(&values[0]),
        "the ATM IV is the priced 12%: {}",
        reply.text
    );
    for (at, ts) in seconds(&reply) {
        let chain = chain_by(&app, &auth, ts).await;
        let atm = atm_of(&chain);
        assert_eq!(named[at], atm, "the strike at {ts}");
        let both = (
            row(&chain, atm)["ce"]["iv"].as_f64(),
            row(&chain, atm)["pe"]["iv"].as_f64(),
        );
        let expected = match both {
            (Some(call), Some(put)) => scaled(&json!((call + put) / 2.0)),
            _ => Value::Null,
        };
        assert_eq!(values[at], expected, "the ATM IV at {ts}");
    }
    app.stop().await;
}

#[tokio::test]
async fn an_iv_with_no_rate_in_force_is_unknown_every_second() {
    let (app, auth, _archive) = priced().await;
    let (id, _) = opened_on(&app, &auth, &PRICED_DAY.to_string()).await;
    let reply = series(&app, &auth, &id, "of=atm_iv").await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    let values = reply.body["value"].as_array().unwrap();
    assert!(!values.is_empty());
    assert!(values.iter().all(Value::is_null), "{}", reply.text);
    app.stop().await;
}

#[tokio::test]
async fn an_iv_asks_for_a_strike_of_the_day_and_a_stock_has_none() {
    let (app, auth) = signed_in().await;
    let (id, _) = opened(&app, &auth).await;
    for (query, path) in [
        ("of=ce_iv", "strike_paise"),
        ("of=pe_iv&strike_paise=1", "strike_paise"),
    ] {
        let reply = series(&app, &auth, &id, query).await;
        assert_eq!(reply.status, 400, "{query}: {}", reply.text);
        assert_eq!(reply.body["error"]["details"][0]["path"], path, "{query}");
    }
    app.stop().await;
}

#[tokio::test]
async fn a_strikes_price_names_the_security_whose_volume_a_chart_reads() {
    let (app, auth) = signed_in().await;
    let (id, replay) = opened(&app, &auth).await;
    let strikes = replay["chain"]["strikes"].as_array().unwrap();
    let strike = strikes[strikes.len() / 2].as_i64().unwrap();
    let first = replay["grid"]["first_ts"].as_u64().unwrap();
    let chain = chain_by(&app, &auth, first).await;
    for of in ["ce", "pe"] {
        let reply = series(&app, &auth, &id, &format!("of={of}&strike_paise={strike}")).await;
        assert_eq!(reply.status, 200, "{}", reply.text);
        assert_eq!(
            reply.body["security_id"],
            row(&chain, strike)[of]["security_id"],
            "{of}"
        );
    }
    let spot = series(&app, &auth, &id, "of=spot").await;
    assert!(
        spot.body.get("security_id").is_none(),
        "an index's spot has no volume"
    );
    app.stop().await;
}
