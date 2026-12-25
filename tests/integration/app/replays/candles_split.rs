use super::book::order;
use super::candles::{id_of, open_candles};
use super::stock_strategy::equity_of;
use super::{REPLAYS, control};
use crate::app::{Auth, Reply, TestApp};
use crate::market_candle_days::{CandleApp, candle_app};
use crate::scaled_days::{Scaled, write_day};
use crate::store_jobs::settled;
use crate::strategy::create;
use reqwest::Method;
use serde_json::{Value, json};
use tempfile::TempDir;
use time::Date;
use time::macros::date;

const STOCK: &str = "TECHM";
const BEFORE: Date = date!(2026 - 10 - 20);
const MONTH: Date = date!(2026 - 10 - 28);
const HELD: i64 = 148_853;
const TRADED: i64 = 297_706;
const FUTURE: i64 = 297_900;
const PUT_BACK: &str =
    "TECHM's share prices are put back as traded: × 2, before its 1:1 bonus of 2026-10-30";
const TWO_SCALES: &str = "TECHM: before its 1:1 bonus of 2026-10-30; its shares, futures and options are on two price scales";

struct Split {
    held: CandleApp,
    _root: TempDir,
}

async fn split() -> Split {
    let root = tempfile::tempdir().unwrap();
    for (date, expiry) in [
        (BEFORE, date!(2026 - 10 - 27)),
        (MONTH, date!(2026 - 11 - 24)),
    ] {
        let day = Scaled {
            date,
            cash: HELD,
            future: Some((expiry, FUTURE)),
            chain: None,
        };
        write_day(root.path(), STOCK, &day);
    }
    let held = candle_app(Some(root.path())).await;
    settled(&held.app).await;
    let pool = &held.app.pool;
    for (kind, lot) in [("equity", 1), ("stock_future", 250)] {
        sqlx::query(
            "insert into lot_sizes (underlying, instrument_kind, lot_size, first_expiry, source, \
             verified, note) values ('TECHM', $1, $2, '2026-10-01', 'test', true, 'test')",
        )
        .bind(kind)
        .bind(lot)
        .execute(pool)
        .await
        .unwrap();
    }
    sqlx::query(
        "insert into stock_splits (symbol, first_day, new_shares, old_shares, kind, source, \
         entered_at, confirmed_by, confirmed_at) \
         select 'TECHM', '2026-10-30', 2, 1, 'bonus', 'test', now(), id, now() \
         from users where username = 'admin'",
    )
    .execute(pool)
    .await
    .unwrap();
    sqlx::query(
        "insert into risk_free_rates (effective_from, rate_ppb, entered_by, entered_at) \
         select '2026-01-01', 52500000, id, now() from users where username = 'admin'",
    )
    .execute(pool)
    .await
    .unwrap();
    Split { held, _root: root }
}

async fn state(app: &TestApp, auth: &Auth, id: &str) -> Value {
    let paused = control(app, auth, id, json!({ "action": "pause" })).await;
    assert_eq!(paused.status, 200, "{}", paused.text);
    paused.body["state"].clone()
}

#[tokio::test]
async fn a_replay_of_a_day_before_the_split_shows_the_shares_where_their_future_stands() {
    let split = split().await;
    let (app, ann) = (&split.held.app, &split.held.ann);
    let opened = open_candles(&split.held, &BEFORE.to_string(), STOCK).await;
    let id = id_of(&opened);
    assert_eq!(opened.body["candles"]["share_prices"], PUT_BACK);
    assert_eq!(state(app, ann, &id).await["spot_paise"], TRADED);
    let spot = format!("{REPLAYS}/{id}/series?of=spot");
    let spot = app.call(Method::GET, &spot, ann, None).await;
    assert_eq!(spot.body["value"][0], TRADED, "{}", spot.text);
    let future = json!({ "kind": "FUT", "expiry": "2026-10-27" });
    let asked = json!({ "instrument": future, "side": "buy", "lots": 1 });
    let bought = order(app, ann, &id, asked).await;
    assert_eq!(bought.status, 200, "{}", bought.text);
    assert_eq!(bought.body["price_paise"], FUTURE, "{}", bought.text);
    let month = open_candles(&split.held, &MONTH.to_string(), STOCK).await;
    id_of(&month);
    let words = format!("{TWO_SCALES}; its share prices are shown as they are held");
    assert_eq!(month.body["candles"]["share_prices"], words);
    split.held.app.stop().await;
}

async fn followed(split: &Split, date: Date, instrument: Value) -> Reply {
    followed_by(split, date, &[instrument]).await
}

async fn followed_by(split: &Split, date: Date, instruments: &[Value]) -> Reply {
    let (app, ann) = (&split.held.app, &split.held.ann);
    let mut spec = equity_of(STOCK);
    let legs = instruments.iter().enumerate().map(|(at, instrument)| {
        let mut leg = spec["legs"][0].clone();
        leg["id"] = json!(format!("leg_{at}"));
        leg["instrument"] = instrument.clone();
        leg
    });
    spec["legs"] = legs.collect();
    let name = format!("on {date} {}", spec["legs"][0]["instrument"]["type"]);
    let made = create(app, ann, &name, spec).await;
    assert_eq!(made.status, 201, "{}", made.text);
    let body = json!({
        "date": date.to_string(), "underlying": STOCK, "source": "candles",
        "strategy": {
            "strategy_id": made.body["id"], "strategy_version": 1, "capital_paise": 50_000_000,
            "fill_model": "next_bar_open", "fill_delay_seconds": 0, "bar_timeframe": "1m",
            "candles": { "path": "adverse", "slippage_paise": 50 },
        },
    });
    app.call(Method::POST, REPLAYS, ann, Some(body)).await
}

#[tokio::test]
async fn a_replay_shows_the_scale_its_strategy_s_run_reads() {
    let split = split().await;
    let (app, ann) = (&split.held.app, &split.held.ann);
    let future = json!({ "type": "future", "slot": "current" });
    let on_future = followed(&split, BEFORE, future.clone()).await;
    let id = id_of(&on_future);
    assert_eq!(on_future.body["candles"]["share_prices"], PUT_BACK);
    assert_eq!(state(app, ann, &id).await["spot_paise"], TRADED);
    let on_shares = followed(&split, BEFORE, json!({ "type": "equity" })).await;
    let id = id_of(&on_shares);
    let words = "TECHM: before its 1:1 bonus of 2026-10-30; its share prices are shown as they are held, as a strategy of the shares alone reads them";
    assert_eq!(on_shares.body["candles"]["share_prices"], words);
    assert_eq!(state(app, ann, &id).await["spot_paise"], HELD);
    let refused = followed(&split, MONTH, future).await;
    assert_eq!(refused.status, 422, "{}", refused.text);
    assert_eq!(refused.body["error"]["code"], "not_backtestable");
    assert_eq!(refused.body["error"]["message"], TWO_SCALES);
    split.held.app.stop().await;
}

#[tokio::test]
async fn a_share_s_candle_bars_name_the_splits_after_their_day_and_stay_as_held() {
    let split = split().await;
    let (app, ann) = (&split.held.app, &split.held.ann);
    let bars = async |key: &str| {
        let query = format!("key={key}&date={BEFORE}&timeframe=5m&source=candles");
        let path = format!("/api/v1/market/bars?{query}");
        let reply = app.call(Method::GET, &path, ann, None).await;
        assert_eq!(reply.status, 200, "{}", reply.text);
        reply.body
    };
    let share = bars("EQ:NSE:TECHM").await;
    assert_eq!(share["bars"][0]["open_paise"], HELD);
    assert_eq!(share["later_splits"], json!(["1:1 bonus of 2026-10-30"]));
    let future = bars("SFUT:NFO:TECHM:2026-10-27").await;
    assert_eq!(future["later_splits"], Value::Null);
    split.held.app.stop().await;
}

#[tokio::test]
async fn a_replay_of_a_day_after_a_row_dated_too_early_names_the_row() {
    let split = split().await;
    sqlx::query("update stock_splits set first_day = '2026-10-20' where symbol = 'TECHM'")
        .execute(&split.held.app.pool)
        .await
        .unwrap();
    let opened = open_candles(&split.held, &BEFORE.to_string(), STOCK).await;
    let id = id_of(&opened);
    let why = "TECHM: its future opened at 2.001 times its share, as before its 1:1 bonus of 2026-10-20, so that row's first day is too early";
    let words = format!("{why}; its share prices are shown as they are held");
    assert_eq!(opened.body["candles"]["share_prices"], words);
    let (app, ann) = (&split.held.app, &split.held.ann);
    assert_eq!(state(app, ann, &id).await["spot_paise"], HELD);
    let shares = followed(&split, BEFORE, json!({ "type": "equity" })).await;
    id_of(&shares);
    assert_eq!(shares.body["candles"]["share_prices"], Value::Null);
    split.held.app.stop().await;
}

#[tokio::test]
async fn a_day_with_no_rate_in_force_shows_the_shares_as_held_and_says_why() {
    let split = split().await;
    sqlx::query("delete from risk_free_rates")
        .execute(&split.held.app.pool)
        .await
        .unwrap();
    let why = "TECHM: before its 1:1 bonus of 2026-10-30; no risk-free rate is in force that day, so what its future costs to carry is unknown";
    let opened = open_candles(&split.held, &BEFORE.to_string(), STOCK).await;
    id_of(&opened);
    let words = format!("{why}; its share prices are shown as they are held");
    assert_eq!(opened.body["candles"]["share_prices"], words);
    let both = [
        json!({ "type": "equity" }),
        json!({ "type": "future", "slot": "current" }),
    ];
    let refused = followed_by(&split, BEFORE, &both).await;
    assert_eq!(refused.status, 422, "{}", refused.text);
    assert_eq!(refused.body["error"]["message"], why);
    split.held.app.stop().await;
}
