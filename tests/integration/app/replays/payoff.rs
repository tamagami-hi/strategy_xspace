use super::REPLAYS;
use super::book::{NIFTY_LOT, refusal};
use crate::app::{Auth, Reply, TestApp};
use crate::archive::{PRICED_DAY, archive_copy, write_priced_day_traded};
use crate::limits::support::archived;
use crate::store_jobs::settled;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::metrics::stats::distribution::normal_cdf;
use tempfile::TempDir;

const EXPIRY: &str = "2026-11-03";
const EXPIRY_MS: u64 = 1_793_700_600_000;
const PRICED_MS: u64 = EXPIRY_MS - 6 * 86_400_000 - 1_000;
const MS_PER_YEAR: f64 = 365.0 * 86_400_000.0;
const RATE: &str = "insert into risk_free_rates (effective_from, rate_ppb, entered_by, entered_at) \
     select '2026-01-01', 55000000, id, now() from users where role = 'admin' limit 1";
const PAISE: i64 = 100;
const STRADDLE: i64 = 2_455_000;
const ATTACHED: &str =
    "a manual book is kept only on a replay with no strategy, and this replay follows one";

struct Priced {
    app: TestApp,
    ann: Auth,
    id: String,
    _archive: TempDir,
}

fn traded(legs: &[Value]) -> Vec<(&'static str, i64, i64)> {
    let side = |leg: &Value| match leg["instrument"]["kind"] == "CE" {
        true => "call",
        false => "put",
    };
    let strike = |leg: &Value| leg["instrument"]["strike_paise"].as_i64().unwrap();
    let price = |leg: &Value| leg["entry_paise"].as_i64().unwrap();
    legs.iter()
        .map(|leg| (side(leg), strike(leg), price(leg)))
        .collect()
}

async fn priced(unquoted: Option<(&str, i64)>, legs: &[Value]) -> Priced {
    let archive = archive_copy();
    write_priced_day_traded(archive.path(), unquoted, &traded(legs));
    let root = archive.path().to_str().unwrap();
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(root))]).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    settled(&app).await;
    sqlx::query(RATE).execute(&app.pool).await.unwrap();
    let body = json!({"date": PRICED_DAY.to_string(), "underlying": "NIFTY"});
    let reply = app.call(Method::POST, REPLAYS, &ann, Some(body)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap().to_string();
    Priced {
        app,
        ann,
        id,
        _archive: archive,
    }
}

fn leg(kind: &str, strike: i64, side: &str, entry_rupees: i64) -> Value {
    json!({
        "instrument": {"kind": kind, "expiry": EXPIRY, "strike_paise": strike},
        "side": side,
        "lots": 1,
        "entry_paise": entry_rupees * PAISE,
        "entry_ts": PRICED_MS,
        "exits": [],
    })
}

async fn imported(priced: &Priced, legs: Vec<Value>) {
    let body = json!({
        "format": "ssp-manual-book",
        "version": 1,
        "underlying": "NIFTY",
        "date": PRICED_DAY.to_string(),
        "legs": legs,
    });
    let path = format!("{REPLAYS}/{}/book", priced.id);
    let reply = priced
        .app
        .call(Method::POST, &path, &priced.ann, Some(body))
        .await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    for leg in reply.body["legs"].as_array().unwrap() {
        assert_eq!(leg["quantity"], NIFTY_LOT, "{}", reply.text);
    }
}

async fn payoff_by(app: &TestApp, auth: &Auth, id: &str, query: &str) -> Reply {
    let path = format!("{REPLAYS}/{id}/payoff{query}");
    app.call(Method::GET, &path, auth, None).await
}

async fn payoff(priced: &Priced, query: &str) -> Value {
    let reply = payoff_by(&priced.app, &priced.ann, &priced.id, query).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body
}

fn paise(rupees: i64) -> i64 {
    rupees * PAISE
}

fn short_straddle() -> Vec<Value> {
    vec![
        leg("CE", STRADDLE, "sell", 150),
        leg("PE", STRADDLE, "sell", 120),
    ]
}

fn iron_fly() -> Vec<Value> {
    vec![
        leg("PE", 2_425_000, "buy", 30),
        leg("PE", STRADDLE, "sell", 120),
        leg("CE", STRADDLE, "sell", 150),
        leg("CE", 2_485_000, "buy", 25),
    ]
}

fn below(answer: &Value, spot_paise: i64) -> f64 {
    let basis = &answer["basis"];
    let forward = basis["forward_paise"].as_f64().unwrap();
    let sigma = basis["atm_iv"].as_f64().unwrap();
    let years = basis["years"].as_f64().unwrap();
    let spread = sigma * years.sqrt();
    normal_cdf(((spot_paise as f64 / forward).ln() + sigma * sigma * years / 2.0) / spread)
}

#[tokio::test]
async fn a_short_straddle_breaks_even_at_its_strike_less_and_plus_its_credit() {
    let legs = short_straddle();
    let priced = priced(None, &legs).await;
    imported(&priced, legs).await;
    let answer = payoff(&priced, "").await;
    assert_eq!(answer["ts"], PRICED_MS, "{answer}");
    assert_eq!(answer["horizon"], EXPIRY, "{answer}");
    assert_eq!(
        answer["breakevens_paise"],
        json!([paise(24_550 - 270), paise(24_550 + 270)]),
        "{answer}"
    );
    assert_eq!(answer["max_profit_paise"], paise(270 * 65), "{answer}");
    assert_eq!(answer["max_profit_unbounded"], false, "{answer}");
    assert_eq!(answer["max_loss_paise"], Value::Null, "{answer}");
    assert_eq!(answer["max_loss_unbounded"], true, "{answer}");
    assert_eq!(answer["risk_reward"], Value::Null, "{answer}");
    let spots = answer["spot_paise"].as_array().unwrap();
    assert_eq!(spots.len(), 201, "{answer}");
    assert_eq!(spots[0], (STRADDLE as f64 * 0.92).round() as i64);
    assert_eq!(spots[100], STRADDLE);
    assert_eq!(spots[200], (STRADDLE as f64 * 1.08).round() as i64);
    assert_eq!(answer["expiry_pnl_paise"][100], paise(270 * 65), "{answer}");
    let t0 = answer["t0_pnl_paise"].as_array().unwrap();
    assert_eq!(t0.len(), 201, "{answer}");
    assert!(t0[100].as_i64().unwrap() < paise(270 * 65), "{answer}");
    priced.app.stop().await;
}

#[tokio::test]
async fn an_iron_fly_keeps_its_credit_at_its_body_and_loses_the_wing_less_it() {
    let legs = iron_fly();
    let priced = priced(None, &legs).await;
    imported(&priced, legs).await;
    let answer = payoff(&priced, "").await;
    let credit = 120 + 150 - 30 - 25;
    let wing = 300;
    assert_eq!(
        answer["breakevens_paise"],
        json!([paise(24_550 - credit), paise(24_550 + credit)]),
        "{answer}"
    );
    assert_eq!(answer["max_profit_paise"], paise(credit * 65), "{answer}");
    assert_eq!(
        answer["max_loss_paise"],
        -paise((wing - credit) * 65),
        "{answer}"
    );
    assert_eq!(answer["max_loss_unbounded"], false, "{answer}");
    let ratio = answer["risk_reward"].as_f64().unwrap();
    assert!((ratio - 5_525.0 / 13_975.0).abs() < 1e-9, "{answer}");
    priced.app.stop().await;
}

#[tokio::test]
async fn the_iron_fly_s_pop_is_the_lognormal_chance_between_its_breakevens() {
    let legs = iron_fly();
    let priced = priced(None, &legs).await;
    imported(&priced, legs).await;
    let answer = payoff(&priced, "").await;
    let basis = &answer["basis"];
    let years = (EXPIRY_MS - PRICED_MS) as f64 / MS_PER_YEAR;
    assert!(
        (basis["years"].as_f64().unwrap() - years).abs() < 1e-12,
        "{answer}"
    );
    assert!(
        (basis["atm_iv"].as_f64().unwrap() - 0.12).abs() < 1e-3,
        "{answer}"
    );
    let forward = basis["forward_paise"].as_f64().unwrap();
    assert!((forward - 2_456_706.0).abs() < 100.0, "{answer}");
    assert_eq!(basis["rate"], 0.055, "{answer}");
    let worked = below(&answer, paise(24_765)) - below(&answer, paise(24_335));
    let found = answer["pop"].as_f64().unwrap();
    assert!((found - worked).abs() < 1e-9, "{found} {worked}");
    assert!(found > 0.3 && found < 0.9, "{found}");
    assert!(
        basis["pop"].as_str().unwrap().contains("lognormal"),
        "{answer}"
    );
    priced.app.stop().await;
}

#[tokio::test]
async fn each_leg_s_greeks_are_the_chain_s_per_unit_times_its_signed_quantity() {
    let legs = short_straddle();
    let priced = priced(None, &legs).await;
    imported(&priced, legs).await;
    let answer = payoff(&priced, "").await;
    let chain_path = format!(
        "/api/v1/market/chain?underlying=NIFTY&ts={}",
        PRICED_MS + 999
    );
    let chain = priced
        .app
        .call(Method::GET, &chain_path, &priced.ann, None)
        .await;
    assert_eq!(chain.status, 200, "{}", chain.text);
    let row = chain.body["strikes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["strike_paise"] == STRADDLE)
        .unwrap()
        .clone();
    let legs = answer["legs"].as_array().unwrap();
    let (call, put) = (&legs[0], &legs[1]);
    assert_eq!(call["quantity"], -NIFTY_LOT, "{answer}");
    for (leg, side) in [(call, "ce"), (put, "pe")] {
        let per_unit = row[side]["delta"].as_f64().unwrap();
        let delta = leg["greeks"]["delta"].as_f64().unwrap();
        assert!((delta - per_unit * -65.0).abs() < 1e-3, "{answer}");
        assert_eq!(leg["iv"], row[side]["iv"], "{answer}");
        assert!(leg["greeks"]["theta"].as_f64().unwrap() > 0.0, "{answer}");
        assert!(leg["greeks"]["vega"].as_f64().unwrap() < 0.0, "{answer}");
        assert!(leg["greeks"]["gamma"].as_f64().unwrap() < 0.0, "{answer}");
    }
    let total = answer["greeks"]["delta"].as_f64().unwrap();
    let each = call["greeks"]["delta"].as_f64().unwrap() + put["greeks"]["delta"].as_f64().unwrap();
    assert!((total - each).abs() < 1e-9, "{answer}");
    priced.app.stop().await;
}

#[tokio::test]
async fn a_leg_with_an_unknown_iv_leaves_its_greeks_and_the_t0_curve_unknown_and_names_why() {
    let legs = vec![
        leg("CE", STRADDLE, "sell", 150),
        leg("CE", 2_485_000, "buy", 25),
    ];
    let priced = priced(Some(("call", 2_485_000)), &legs).await;
    imported(&priced, legs).await;
    let answer = payoff(&priced, "").await;
    let legs = answer["legs"].as_array().unwrap();
    assert!(legs[0]["greeks"]["delta"].is_f64(), "{answer}");
    let unknown = &legs[1];
    assert_eq!(unknown["iv"], Value::Null, "{answer}");
    assert_eq!(unknown["greeks"], Value::Null, "{answer}");
    assert_eq!(unknown["unknown"]["code"], "no_quote", "{answer}");
    assert_eq!(
        unknown["unknown"]["words"], "the strike has no bid and no ask",
        "{answer}"
    );
    assert_eq!(answer["greeks"], Value::Null, "{answer}");
    assert_eq!(answer["t0_pnl_paise"], Value::Null, "{answer}");
    assert_eq!(answer["t0_unknown"][0]["leg"], 2, "{answer}");
    assert_eq!(answer["t0_unknown"][0]["code"], "no_quote", "{answer}");
    assert_eq!(
        answer["max_loss_paise"],
        -paise((300 - 125) * 65),
        "{answer}"
    );
    assert!(answer["pop"].is_f64(), "{answer}");
    priced.app.stop().await;
}

#[tokio::test]
async fn a_naked_short_call_s_max_loss_is_marked_unbounded() {
    let legs = vec![leg("CE", 2_485_000, "sell", 50)];
    let priced = priced(None, &legs).await;
    imported(&priced, legs).await;
    let answer = payoff(&priced, "").await;
    assert_eq!(answer["max_loss_unbounded"], true, "{answer}");
    assert_eq!(answer["max_loss_paise"], Value::Null, "{answer}");
    assert_eq!(answer["max_profit_paise"], paise(50 * 65), "{answer}");
    assert_eq!(
        answer["breakevens_paise"],
        json!([paise(24_900)]),
        "{answer}"
    );
    let worked = below(&answer, paise(24_900));
    let found = answer["pop"].as_f64().unwrap();
    assert!((found - worked).abs() < 1e-9, "{found} {worked}");
    priced.app.stop().await;
}

#[tokio::test]
async fn only_the_included_legs_are_priced_and_an_unheld_leg_or_a_later_second_is_refused() {
    let legs = iron_fly();
    let priced = priced(None, &legs).await;
    imported(&priced, legs).await;
    let answer = payoff(&priced, "?include=2,3").await;
    let legs = answer["legs"].as_array().unwrap();
    let ids: Vec<&Value> = legs.iter().map(|leg| &leg["leg"]).collect();
    assert_eq!(ids, [&json!(2), &json!(3)], "{answer}");
    assert_eq!(answer["max_loss_unbounded"], true, "{answer}");
    let unheld = payoff_by(&priced.app, &priced.ann, &priced.id, "?include=9").await;
    assert_eq!(unheld.status, 400, "{}", unheld.text);
    assert_eq!(unheld.body["error"]["details"][0]["path"], "include");
    let later = format!("?ts={}", PRICED_MS + 60_000);
    let later = payoff_by(&priced.app, &priced.ann, &priced.id, &later).await;
    assert_eq!(later.status, 400, "{}", later.text);
    assert_eq!(later.body["error"]["details"][0]["path"], "ts");
    let admin = priced.app.admin().await;
    let theirs = payoff_by(&priced.app, &admin, &priced.id, "").await;
    assert_eq!(theirs.status, 404, "{}", theirs.text);
    priced.app.stop().await;
}

#[tokio::test]
async fn an_empty_book_answers_no_curve_and_names_why() {
    let priced = priced(None, &[]).await;
    let answer = payoff(&priced, "").await;
    assert_eq!(answer["legs"], json!([]), "{answer}");
    assert_eq!(answer["expiry_pnl_paise"], Value::Null, "{answer}");
    assert_eq!(answer["unknown"]["code"], "no_legs", "{answer}");
    priced.app.stop().await;
}

#[tokio::test]
async fn a_replay_with_a_strategy_attached_has_no_payoff() {
    let work = archived().await;
    super::registered(&work.app).await;
    let body = super::attached::attached_on(work.strategy, "2026-10-26");
    let reply = super::attached::post(&work.app, &work.owner, body).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let id = reply.body["replay_id"].as_str().unwrap();
    let refused = payoff_by(&work.app, &work.owner, id, "").await;
    assert_eq!(
        refusal(&refused, "book_refused"),
        ("strategy_attached".to_string(), ATTACHED.to_string())
    );
    work.app.stop().await;
}
