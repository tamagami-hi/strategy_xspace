use crate::app::{Auth, TestApp};
use crate::market_candle_days::{candle_app, candle_root, fixtures};
use crate::market_stock_minutes::read_lists;
use crate::runs::post_run;
use crate::runs_ohlc::{adverse, candle_week, code, ohlc_body, put_credit, strategy_of};
use reqwest::Method;
use serde_json::{Value, json};

const CANDLE_DAYS: &str = "/api/v1/market/candle-days";
const LOTS: &str = "/api/v1/admin/lot-sizes";
const RUNS_FROM: &str = "runs_from";

async fn days_of(app: &TestApp, auth: &Auth, source: &str) -> Value {
    let path = format!("{CANDLE_DAYS}?source={source}");
    let reply = app.call(Method::GET, &path, auth, None).await;
    assert_eq!(reply.status, 200, "{source}: {}", reply.text);
    reply.body
}

async fn without_lots(app: &TestApp, underlying: &str) {
    sqlx::query("delete from lot_sizes where underlying = $1")
        .bind(underlying)
        .execute(&app.pool)
        .await
        .unwrap();
}

async fn lot_entered(app: &TestApp, admin: &Auth, (name, kind): (&str, &str), first_expiry: &str) {
    let row = json!({ "underlying": name, "instrument_kind": kind, "lot_size": 65,
                      "first_expiry": first_expiry });
    let reply = app.call(Method::POST, LOTS, admin, Some(row)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
}

#[tokio::test]
async fn an_index_names_the_first_day_its_candles_have_rows_of_their_own_from() {
    let held = candle_app(Some(&candle_week())).await;
    let app = &held.app;
    let admin = app.admin().await;
    let nifty = "index:NIFTY";
    let as_seeded = days_of(app, &admin, nifty).await;
    assert_eq!(as_seeded[RUNS_FROM], json!({ "options": "2026-07-27" }));
    without_lots(app, "NIFTY").await;
    let option = ("NIFTY", "index_option");
    lot_entered(app, &admin, option, "2026-08-05").await;
    let none = days_of(app, &admin, nifty).await;
    assert_eq!(none[RUNS_FROM], json!({ "options": null }));
    lot_entered(app, &admin, option, "2026-08-04").await;
    let later = days_of(app, &admin, nifty).await;
    assert_eq!(later[RUNS_FROM], json!({ "options": "2026-07-29" }));
    assert_eq!(later["days"], as_seeded["days"]);
    let strategy = strategy_of(app, &admin, put_credit()).await;
    let from = |date: &str| {
        let mut body = ohlc_body(strategy, adverse());
        body["date_from"] = json!(date);
        body["date_to"] = json!("2026-07-31");
        body
    };
    for day in ["2026-07-28", "2026-07-29"] {
        let accepted = post_run(app, &admin, from(day)).await;
        assert_eq!(accepted.status, 202, "{day}: {}", accepted.text);
    }
    without_lots(app, "NIFTY").await;
    let banknifty = ("BANKNIFTY", "index_option");
    lot_entered(app, &admin, banknifty, "2020-01-02").await;
    let refused = post_run(app, &admin, from("2026-07-29")).await;
    let expected = (422, Some("not_backtestable"));
    assert_eq!(code(&refused), expected, "{}", refused.text);
    lot_entered(app, &admin, option, "2026-07-28").await;
    let older = days_of(app, &admin, nifty).await;
    assert_eq!(older[RUNS_FROM], json!({ "options": "2026-07-27" }));
    held.app.stop().await;
}

#[tokio::test]
async fn a_coarser_run_starts_with_the_days_only_its_own_folder_holds() {
    let held = candle_app(Some(&fixtures().join("candles/RUN_5M"))).await;
    let minute = days_of(&held.app, &held.ann, "index:NIFTY").await;
    assert_eq!(minute[RUNS_FROM], json!({ "options": "2026-07-27" }));
    let five = days_of(&held.app, &held.ann, "index:NIFTY&timeframe=5m").await;
    assert_eq!(five["coarse_days"], json!(["2026-07-24"]), "{five}");
    assert_eq!(five[RUNS_FROM], json!({ "options": "2026-07-24" }));
    held.app.stop().await;
}

#[tokio::test]
async fn a_stock_names_the_first_day_of_its_options_its_futures_and_its_shares() {
    let copy = tempfile::tempdir().unwrap();
    crate::archive::copy_tree(&candle_root(), copy.path());
    for held in ["CHAIN/NSE/M_M", "FUTURES/NSE/M_M", "EQUITY/NSE"] {
        let folder = format!("1MIN/{held}/2026");
        std::fs::create_dir_all(copy.path().join(&folder)).unwrap();
        let day = format!("{folder}/2026-10-29.bin.zst");
        let from = fixtures().join("candles/SIDS").join(&day);
        std::fs::copy(from, copy.path().join(&day)).unwrap();
    }
    let held = candle_app(Some(copy.path())).await;
    read_lists(&held).await;
    let admin = held.app.admin().await;
    let mm = "stock:M%26M";
    let shares = days_of(&held.app, &admin, mm).await;
    assert_eq!(shares["days"][0]["date"], "2024-03-27", "{shares}");
    let expected = json!({ "options": null, "futures": null, "equity": "2026-10-29" });
    assert_eq!(shares[RUNS_FROM], expected);
    let future = ("M&M", "stock_future");
    lot_entered(&held.app, &admin, future, "2026-11-24").await;
    let futures = days_of(&held.app, &admin, mm).await;
    let expected = json!({ "options": null, "futures": "2026-10-29", "equity": "2026-10-29" });
    assert_eq!(futures[RUNS_FROM], expected);
    held.app.stop().await;
}

#[tokio::test]
async fn a_name_with_no_days_to_answer_names_no_first_day() {
    let held = candle_app(Some(&candle_root())).await;
    read_lists(&held).await;
    for source in ["index:NIFTY100", "index:NIFTYNXT50", "stock:INFY"] {
        let answer = days_of(&held.app, &held.ann, source).await;
        assert_ne!(answer["reason"], Value::Null, "{source}");
        assert!(answer.get(RUNS_FROM).is_none(), "{source}: {answer}");
    }
    held.app.stop().await;
}
