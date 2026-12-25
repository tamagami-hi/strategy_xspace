use crate::app::{Auth, TestApp};
use crate::builder::ended;
use crate::isolation::caller_of;
use crate::replays::{REPLAYS, control, listen, until};
use crate::runs::{post_run, run_body};
use crate::runs_hybrid_stock::{equity_from_0915, stock_app};
use crate::runs_ohlc::{adverse, code, ohlc_body, strategy_of};
use crate::store_jobs::settled;
use reqwest::Method;
use serde_json::{Value, json};
use ssp_app::jobs::builder::run_folder;
use ssp_core::results::json::read_json;
use uuid::Uuid;

const ON_CANDLES: &str = "2026-10-29";
const PER_SECOND: &str = "2026-10-30";
const NO_LOT: &str = "the first one entered, from the contract expiring 2026-12-29, cannot be carried back over its demerger of 2026-11-27";

async fn lots_from(first_expiry: &str) -> (TestApp, Auth) {
    let app = stock_app().await;
    let admin = app.admin().await;
    settled(&app).await;
    sqlx::query(
        "insert into charge_rates (exchange, instrument_kind, component, side, basis, rate_ppb, \
         applies_to, effective_from, source, note) \
         select exchange, 'stock_option', component, side, basis, rate_ppb, applies_to, \
         effective_from, source, note from charge_rates \
         where exchange = 'NSE' and instrument_kind = 'index_option'",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    for kind in ["stock_future", "stock_option"] {
        let row = json!({
            "underlying": "M&M", "instrument_kind": kind, "lot_size": 200,
            "first_expiry": first_expiry, "note": "test",
        });
        let path = "/api/v1/admin/lot-sizes";
        let added = app.call(Method::POST, path, &admin, Some(row)).await;
        assert_eq!(added.status, 201, "{}", added.text);
    }
    (app, admin)
}

async fn demerged(app: &TestApp) {
    sqlx::query(
        "insert into stock_splits (symbol, first_day, new_shares, old_shares, kind, event, \
         source, entered_at, confirmed_by, confirmed_at) \
         select 'M&M', '2026-11-27', 5, 4, 'split', 'demerger', 'test', now(), id, now() \
         from users where username = 'admin'",
    )
    .execute(&app.pool)
    .await
    .unwrap();
}

fn future(slot: &str) -> Value {
    equity_from_0915(json!({ "type": "future", "slot": slot }))
}

fn future_and_option() -> Value {
    let mut spec = future("current");
    let mut option = spec["legs"][0].clone();
    option["id"] = json!("ce");
    option["instrument"] = json!({ "type": "option", "side": "CE" });
    option["strike"] = json!({ "type": "strike_type", "selection": "ATM" });
    spec["legs"].as_array_mut().unwrap().push(option);
    spec
}

fn stood(labels: &Value) -> Vec<String> {
    let labels = labels.as_array().unwrap().iter().filter_map(Value::as_str);
    let own = labels.filter(|label| label.starts_with("Stand-in lot"));
    own.map(str::to_string).collect()
}

async fn of_its_run(app: &TestApp, admin: &Auth, body: Value) -> Value {
    let posted = post_run(app, admin, body).await;
    assert_eq!(posted.status, 202, "{}", posted.text);
    let run: Uuid = posted.body["run_id"].as_str().unwrap().parse().unwrap();
    assert_eq!(ended(app, run).await, ("done".to_string(), None));
    let folder = run_folder(app.data_path(), caller_of(app, "admin").await.id, run);
    read_json(&folder.join("metrics.json")).unwrap()
}

fn followed(strategy: Uuid, date: &str) -> Value {
    let mut following = json!({
        "strategy_id": strategy, "strategy_version": 1, "capital_paise": 50_000_000,
        "fill_model": "next_touch",
    });
    let mut body = json!({ "date": date, "underlying": "M&M" });
    if date == ON_CANDLES {
        body["source"] = json!("candles");
        following["fill_model"] = json!("next_bar_open");
        following["bar_timeframe"] = json!("1m");
        following["candles"] = adverse();
    }
    body["strategy"] = following;
    body
}

async fn of_its_replay(app: &TestApp, admin: &Auth, body: Value) -> Value {
    let opened = app.call(Method::POST, REPLAYS, admin, Some(body)).await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    let id = opened.body["replay_id"].as_str().unwrap();
    let heard = listen(app, admin, id).await;
    let last = opened.body["grid"]["last_ts"].as_u64().unwrap();
    let moved = control(app, admin, id, json!({ "action": "seek", "ts": last })).await;
    assert_eq!(moved.status, 200, "{}", moved.text);
    until(&heard, "end", 1).await;
    let end = heard.named("end")[0].clone();
    heard.hang_up();
    end["summary"].clone()
}

#[tokio::test]
async fn a_replay_of_futures_names_the_lots_its_one_day_run_does_and_no_other_contract_s() {
    let (app, admin) = lots_from("2027-03-30").await;
    let cases = [
        (future("current"), PER_SECOND, "2026-11-24"),
        (future("mid"), PER_SECOND, "2026-12-29"),
        (future("current"), ON_CANDLES, "2026-11-24"),
        (future_and_option(), ON_CANDLES, "2026-11-24"),
    ];
    for (spec, date, expiry) in cases {
        let strategy = strategy_of(&app, &admin, spec).await;
        let mut body = match date == ON_CANDLES {
            true => ohlc_body(strategy, adverse()),
            false => run_body(strategy, date, date),
        };
        (body["date_from"], body["date_to"]) = (json!(date), json!(date));
        let run = of_its_run(&app, &admin, body).await;
        let named = stood(&run["labels"]);
        assert!(!named.is_empty(), "{run}");
        let own = format!("used for the contract expiring {expiry}");
        assert!(named.iter().all(|label| label.ends_with(&own)), "{named:?}");
        let replay = of_its_replay(&app, &admin, followed(strategy, date)).await;
        assert_eq!(stood(&replay["labels"]), named, "{date} {expiry}");
        assert_eq!(replay, run, "{date} {expiry}");
    }
    app.stop().await;
}

#[tokio::test]
async fn a_day_no_lot_can_serve_is_refused_by_the_event_in_the_way_to_a_strategy_and_the_book() {
    let (app, admin) = lots_from("2026-12-29").await;
    demerged(&app).await;
    let strategy = strategy_of(&app, &admin, future("current")).await;
    for date in [PER_SECOND, ON_CANDLES] {
        let asked = Some(followed(strategy, date));
        let refused = app.call(Method::POST, REPLAYS, &admin, asked).await;
        let expected = (422, Some("not_backtestable"));
        assert_eq!(code(&refused), expected, "{date}: {}", refused.text);
        let said = format!("M&M: no lot size for its contract expiring 2026-11-24: {NO_LOT}");
        assert_eq!(refused.body["error"]["message"], said);
    }
    let body = json!({ "date": PER_SECOND, "underlying": "M&M" });
    let opened = app.call(Method::POST, REPLAYS, &admin, Some(body)).await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    let id = opened.body["replay_id"].as_str().unwrap();
    let path = format!("{REPLAYS}/{id}/orders");
    let order = |expiry: &str| {
        let instrument = json!({ "kind": "FUT", "expiry": expiry });
        json!({ "instrument": instrument, "side": "buy", "lots": 1 })
    };
    let current = Some(order("2026-11-24"));
    let refused = app.call(Method::POST, &path, &admin, current).await;
    let said =
        format!("no lot size is in force for M&M stock futures expiring on 2026-11-24: {NO_LOT}");
    assert_eq!(refused.body["error"]["message"], said, "{}", refused.text);
    let mid = Some(order("2026-12-29"));
    let bought = app.call(Method::POST, &path, &admin, mid).await;
    assert_eq!(bought.body["quantity"], 200, "{}", bought.text);
    app.stop().await;
}
