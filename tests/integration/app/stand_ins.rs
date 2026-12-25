use crate::app::{Auth, Reply, TestApp};
use crate::builder::ended;
use crate::isolation::caller_of;
use crate::replays::{REPLAYS, control, listen, scans_seen, until};
use crate::runs::{RUNS, post_run, run_body};
use crate::runs_ohlc::{
    adverse, candle_app, candle_week, code, ohlc_body, put_credit, strategy_of,
};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::backtest::record::{RUN_FILE, RunRecord};
use ssp_core::results::json::read_json;
use uuid::Uuid;

const MONDAY: &str = "2026-07-27";
const FRIDAY: &str = "2026-07-31";
const FIRST_LOT: &str = "2026-08-05";
const LOT: &str = "Stand-in lot size: NIFTY options 65, really from the contract expiring 2026-08-05, used for contracts expiring 2026-07-28 to 2026-08-04";
const CHARGE: &str = "Stand-in charge: NIFTY, NSE index options, really from 2026-08-03, used for the days 2026-07-27 to 2026-07-31: SEBI fee 0.0001%";

async fn rows_of_august(app: &TestApp, admin: &Auth) {
    for sql in [
        "delete from lot_sizes where underlying = 'NIFTY'",
        "update charge_rates set effective_from = '2026-08-03' where component = 'sebi_fee' \
         and exchange = 'NSE' and instrument_kind = 'index_option'",
    ] {
        sqlx::query(sql).execute(&app.pool).await.unwrap();
    }
    let row = json!({ "underlying": "NIFTY", "instrument_kind": "index_option", "lot_size": 65,
                      "first_expiry": "2026-08-05" });
    let entered = app
        .call(Method::POST, "/api/v1/admin/lot-sizes", admin, Some(row))
        .await;
    assert_eq!(entered.status, 201, "{}", entered.text);
}

struct Held {
    app: TestApp,
    ann: Auth,
    ben: Auth,
    strategy: Uuid,
}

async fn held() -> Held {
    let app = candle_app(Some(&candle_week())).await;
    let admin = app.admin().await;
    let (ann, ben) = (app.user(&admin, "ann").await, app.user(&admin, "ben").await);
    rows_of_august(&app, &admin).await;
    scans_seen(&app).await;
    let strategy = strategy_of(&app, &ann, put_credit()).await;
    Held {
        app,
        ann,
        ben,
        strategy,
    }
}

impl Held {
    async fn asked(&self, auth: &Auth, query: &str) -> Reply {
        let path = format!(
            "/api/v1/strategies/{}/versions/1/stand-ins?{query}",
            self.strategy
        );
        self.app.call(Method::GET, &path, auth, None).await
    }

    fn week(&self) -> Value {
        let mut body = ohlc_body(self.strategy, adverse());
        body["date_from"] = json!(MONDAY);
        body["date_to"] = json!(FRIDAY);
        body
    }
}

fn over(from: &str, to: &str, mode: &str) -> String {
    format!("from={from}&to={to}&data_mode={mode}&bar_timeframe=1m")
}

fn said(labels: &Value) -> Vec<&str> {
    let labels = labels.as_array().unwrap().iter();
    let each = labels.filter_map(Value::as_str);
    each.filter(|label| label.starts_with("Stand-in "))
        .collect()
}

#[tokio::test]
async fn the_stand_ins_are_named_before_a_run_on_it_and_in_each_of_its_views() {
    let held = held().await;
    let (app, ann) = (&held.app, &held.ann);
    let before = held.asked(ann, &over(MONDAY, FRIDAY, "ohlc")).await;
    assert_eq!(before.status, 200, "{}", before.text);
    assert_eq!(before.body["notes"], json!([LOT, CHARGE]));
    let posted = post_run(app, ann, held.week()).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(app, run).await, ("done".to_string(), None));
    let folder = run_folder(app.data_path(), caller_of(app, "ann").await.id, run);
    let record: RunRecord = read_json(&folder.join(RUN_FILE)).unwrap();
    let kept = record.stand_ins.unwrap();
    assert_eq!((kept.lot_sizes.len(), kept.charges.len()), (1, 1));
    assert_eq!(kept.sentences(&record.underlying), [LOT, CHARGE]);
    let metrics = format!("{RUNS}/{run}/metrics");
    let base = app.call(Method::GET, &metrics, ann, None).await;
    assert_eq!(
        said(&base.body["metrics"]["labels"]),
        [LOT, CHARGE],
        "{}",
        base.text
    );
    assert!(
        base.body["metrics"]["net_pnl"]["value"].is_i64(),
        "{}",
        base.text
    );
    let settings = json!({ "settings": { "slippage_pct_ppb": 10_000_000 } });
    let path = format!("{RUNS}/{run}/adjustments");
    let made = app.call(Method::POST, &path, ann, Some(settings)).await;
    assert!(made.status < 300, "{}", made.text);
    let id = made.body["adjustment_id"].as_str().unwrap();
    let view = app
        .call(
            Method::GET,
            &format!("{metrics}?adjustment={id}"),
            ann,
            None,
        )
        .await;
    assert_eq!(
        said(&view.body["metrics"]["labels"]),
        [LOT, CHARGE],
        "{}",
        view.text
    );
    assert!(
        view.body["metrics"]["net_pnl"]["value"].is_i64(),
        "{}",
        view.text
    );
    held.app.stop().await;
}

#[tokio::test]
async fn only_dates_before_the_first_rows_have_a_note_and_both_sources_are_asked() {
    let held = held().await;
    let notes = |reply: Reply| {
        assert_eq!(reply.status, 200, "{}", reply.text);
        reply.body["notes"].clone()
    };
    let cases = [
        (over("2026-10-26", "2026-10-30", "per_second"), json!([])),
        (over(MONDAY, FRIDAY, "per_second"), json!([])),
        (over(MONDAY, "2026-10-30", "hybrid"), json!([LOT, CHARGE])),
        (over("2026-07-20", "2026-07-24", "ohlc"), json!([])),
    ];
    for (query, expected) in cases {
        let found = notes(held.asked(&held.ann, &query).await);
        assert_eq!(found, expected, "{query}");
    }
    held.app.stop().await;
}

#[tokio::test]
async fn a_bad_question_is_refused_and_another_user_s_strategy_is_not_found() {
    let held = held().await;
    for query in [
        "",
        "from=2026-07-27&to=2026-07-31",
        &over(FRIDAY, MONDAY, "ohlc"),
        &over("soon", FRIDAY, "ohlc"),
        &over(MONDAY, FRIDAY, "weekly"),
        "from=2026-07-27&to=2026-07-31&data_mode=ohlc&bar_timeframe=7m",
    ] {
        let refused = held.asked(&held.ann, query).await;
        let expected = (400, Some("validation_failed"));
        assert_eq!(code(&refused), expected, "{query}: {}", refused.text);
    }
    let query = over(MONDAY, FRIDAY, "ohlc");
    assert_eq!(held.asked(&held.ben, &query).await.status, 404);
    held.app.stop().await;
}

#[tokio::test]
async fn a_replay_of_an_older_day_trades_the_stand_ins_and_ends_as_its_one_day_run() {
    let held = held().await;
    let (app, ann) = (&held.app, &held.ann);
    let mut day = held.week();
    day["date_to"] = json!(MONDAY);
    let posted = post_run(app, ann, day).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(app, run).await, ("done".to_string(), None));
    let folder = run_folder(app.data_path(), caller_of(app, "ann").await.id, run);
    let metrics: Value = read_json(&folder.join("metrics.json")).unwrap();
    let body = json!({
        "date": MONDAY, "underlying": "NIFTY", "source": "candles",
        "strategy": {
            "strategy_id": held.strategy, "strategy_version": 1, "capital_paise": 50_000_000,
            "fill_model": "next_bar_open", "bar_timeframe": "1m", "candles": adverse(),
        },
    });
    let opened = app.call(Method::POST, REPLAYS, ann, Some(body)).await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    let id = opened.body["replay_id"].as_str().unwrap();
    let heard = listen(app, ann, id).await;
    let last = opened.body["grid"]["last_ts"].as_u64().unwrap();
    let moved = control(app, ann, id, json!({ "action": "seek", "ts": last })).await;
    assert_eq!(moved.status, 200, "{}", moved.text);
    until(&heard, "end", 1).await;
    let end = heard.named("end")[0].clone();
    let labels = &end["summary"]["labels"];
    let lot = "Stand-in lot size: NIFTY options 65, really from the contract expiring 2026-08-05, used for the contract expiring 2026-07-28";
    let charge = "Stand-in charge: NIFTY, NSE index options, really from 2026-08-03, used for the day 2026-07-27: SEBI fee 0.0001%";
    assert_eq!(said(labels), [lot, charge], "{end}");
    assert!(end["summary"]["net_pnl"]["value"].is_i64(), "{end}");
    assert_eq!(end["summary"], metrics);
    heard.hang_up();
    held.app.stop().await;
}

#[tokio::test]
async fn a_book_of_an_older_day_takes_the_stand_in_lot_and_names_what_it_took() {
    let held = held().await;
    let (app, ann) = (&held.app, &held.ann);
    let body = json!({ "date": MONDAY, "underlying": "NIFTY", "source": "candles" });
    let opened = app.call(Method::POST, REPLAYS, ann, Some(body)).await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    let id = opened.body["replay_id"].as_str().unwrap().to_string();
    let instrument = json!({ "kind": "PE", "expiry": "2026-07-28", "strike_paise": 2_500_000 });
    let order = json!({ "instrument": instrument, "side": "buy", "lots": 1 });
    let path = format!("{REPLAYS}/{id}/orders");
    let bought = app.call(Method::POST, &path, ann, Some(order)).await;
    assert_eq!(bought.status, 200, "{}", bought.text);
    assert_eq!(bought.body["quantity"], 65, "{}", bought.text);
    let charging = json!({ "on": true });
    let path = format!("{REPLAYS}/{id}/book/charges");
    let book = app.call(Method::PUT, &path, ann, Some(charging)).await;
    assert_eq!(book.status, 200, "{}", book.text);
    let lot = "Stand-in lot size: NIFTY options 65, really from the contract expiring 2026-08-05, used for the contract expiring 2026-07-28";
    let charge = "Stand-in charge: NIFTY, NSE index options, really from 2026-08-03, used for the day 2026-07-27: SEBI fee 0.0001%";
    let book = &book.body;
    assert_eq!(book["stand_ins"], json!([lot, charge]), "{book}");
    assert!(book["charges"]["charges_paise"].is_i64(), "{book}");
    held.app.stop().await;
}

#[tokio::test]
async fn a_run_on_dates_with_their_own_rows_names_nothing() {
    let held = held().await;
    let (app, ann) = (&held.app, &held.ann);
    let body = run_body(held.strategy, "2026-10-26", "2026-10-28");
    let posted = post_run(app, ann, body).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(app, run).await, ("done".to_string(), None));
    let folder = run_folder(app.data_path(), caller_of(app, "ann").await.id, run);
    let written: Value = read_json(&folder.join(RUN_FILE)).unwrap();
    assert!(written.get("stand_ins").is_none(), "{written}");
    held.app.stop().await;
}

#[tokio::test]
async fn a_version_says_from_which_day_every_row_is_its_own() {
    let held = held().await;
    let (app, ann) = (&held.app, &held.ann);
    let path = format!("/api/v1/strategies/{}/versions/1", held.strategy);
    let version = app.call(Method::GET, &path, ann, None).await;
    assert_eq!(version.status, 200, "{}", version.text);
    assert_eq!(version.body["own_rows_from"], FIRST_LOT, "{}", version.text);
    let from = over(FIRST_LOT, FIRST_LOT, "per_second");
    assert_eq!(held.asked(ann, &from).await.body["notes"], json!([]));
    held.app.stop().await;
}
