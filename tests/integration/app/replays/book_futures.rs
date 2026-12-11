use super::book::{NIFTY_LOT, book_of, order, refusal};
use super::candles::open_candles;
use super::{REPLAYS, control, registered};
use crate::app::{Auth, TestApp};
use crate::market_candle_days::{candle_app, candle_root};
use reqwest::Method;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::MatrixKind;
use ssp_core::archive::matrix::columns::Leg;
use ssp_core::archive::matrix::day::MatrixDay;
use std::path::{Path, PathBuf};
use time::macros::date;

const DAY: &str = "2026-10-29";
const NEAR: &str = "2026-11-24";
const MID: &str = "2026-12-29";
const MILLIS: u64 = 1_000;
const STOCK_LOT: i64 = 200;

fn examples(case: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/fixtures/examples/matrix-runs")
        .join(case)
}

fn future(expiry: &str, side: &str, lots: i64) -> Value {
    json!({"instrument": {"kind": "FUT", "expiry": expiry}, "side": side, "lots": lots})
}

struct Tape {
    seconds: Vec<u64>,
    millis: Vec<u64>,
    near: Vec<Option<i64>>,
    mid: Vec<Option<i64>>,
}

fn tape(kind: MatrixKind, symbol: &str) -> Tape {
    let symbols = [symbol.to_string()];
    let columns = [Column::Price(PriceField::Ltp)];
    let day = MatrixDay::open(
        &examples("regular"),
        kind,
        date!(2026 - 10 - 29),
        &symbols,
        &columns,
    )
    .unwrap();
    let row = day.row_of(symbol).unwrap();
    let frames = 0..day.len();
    let of = |leg| {
        frames
            .clone()
            .map(|frame| day.price(frame, row, leg, PriceField::Ltp))
            .collect()
    };
    Tape {
        seconds: frames.clone().map(|frame| day.second(frame)).collect(),
        millis: frames
            .clone()
            .map(|frame| day.timestamp_ms(frame))
            .collect(),
        near: of(Leg::FutCurrent),
        mid: of(Leg::FutMid),
    }
}

async fn app_on(case: &str) -> (TestApp, Auth) {
    let root = examples(case);
    let app = TestApp::start_with(&[("SSP_ARCHIVE_DIR", Some(root.to_str().unwrap()))]).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    registered(&app).await;
    (app, ann)
}

async fn replay_of(app: &TestApp, auth: &Auth, underlying: &str) -> (String, u64) {
    let body = json!({"date": DAY, "underlying": underlying});
    let reply = app.call(Method::POST, REPLAYS, auth, Some(body)).await;
    assert_eq!(reply.status, 201, "{}", reply.text);
    let first = reply.body["grid"]["first_ts"].as_u64().unwrap() / MILLIS;
    (reply.body["replay_id"].as_str().unwrap().to_string(), first)
}

async fn seek(app: &TestApp, auth: &Auth, id: &str, second: u64) -> Value {
    let body = json!({"action": "seek", "ts": second * MILLIS});
    let reply = control(app, auth, id, body).await;
    assert_eq!(reply.status, 200, "{}", reply.text);
    reply.body["state"].clone()
}

fn at_or_before(tape: &Tape, second: u64) -> usize {
    tape.seconds
        .iter()
        .rposition(|held| *held <= second)
        .unwrap()
}

#[tokio::test]
async fn an_index_future_on_the_day_s_futures_file_fills_at_its_last_traded_price() {
    let (app, ann) = app_on("regular").await;
    let tape = tape(MatrixKind::IndexFno, "NIFTY");
    let (id, first) = replay_of(&app, &ann, "NIFTY").await;
    let frame = at_or_before(&tape, first);
    let entry = tape.near[frame].unwrap();
    let bought = order(&app, &ann, &id, future(NEAR, "buy", 1)).await;
    assert_eq!(bought.status, 200, "{}", bought.text);
    assert_eq!(bought.body["price_paise"], entry, "{}", bought.text);
    assert_eq!(bought.body["ts"], first * MILLIS);
    assert_eq!(bought.body["price_ts"], tape.millis[frame]);
    assert_eq!(bought.body["quantity"], NIFTY_LOT);
    assert_eq!(bought.body["instrument"]["kind"], "FUT");
    let later = first + 4;
    let state = seek(&app, &ann, &id, later).await;
    let now = tape.near[at_or_before(&tape, later)].unwrap();
    assert_ne!(now, entry);
    let leg = &state["book"]["legs"][0];
    assert_eq!(leg["ltp_paise"], now, "{state}");
    assert_eq!(leg["mtm_paise"], (now - entry) * NIFTY_LOT, "{state}");
    let sold = order(&app, &ann, &id, future(MID, "sell", 2)).await;
    assert_eq!(sold.status, 200, "{}", sold.text);
    let mid = tape.mid[at_or_before(&tape, later)].unwrap();
    assert_eq!(sold.body["price_paise"], mid, "{}", sold.text);
    assert_eq!(sold.body["quantity"], 2 * NIFTY_LOT);
    let elsewhere = order(&app, &ann, &id, future("2026-10-27", "buy", 1)).await;
    let held =
        "the day's futures expire on 2026-11-24, 2026-12-29 and 2027-01-26, not on 2026-10-27";
    assert_eq!(
        refusal(&elsewhere, "order_refused"),
        ("not_in_day".to_string(), held.to_string())
    );
    let read = book_of(&app, &ann, &id, "").await;
    assert_eq!(
        read.body["legs"].as_array().unwrap().len(),
        2,
        "{}",
        read.text
    );
    app.stop().await;
}

#[tokio::test]
async fn an_index_day_whose_futures_file_has_no_row_for_it_refuses_a_future_and_says_so() {
    let (app, ann) = app_on("missing").await;
    let (id, _) = replay_of(&app, &ann, "NIFTY").await;
    let refused = order(&app, &ann, &id, future(NEAR, "buy", 1)).await;
    let words = "the replay's day holds no future: 2026-10-29's INDICES_FnO file has no NIFTY row";
    assert_eq!(
        refusal(&refused, "order_refused"),
        ("no_future".to_string(), words.to_string())
    );
    app.stop().await;
}

#[tokio::test]
async fn a_stock_future_on_the_day_s_stocks_file_fills_at_its_last_traded_price() {
    let (app, ann) = app_on("regular").await;
    sqlx::query(
        "insert into lot_sizes (underlying, instrument_kind, lot_size, first_expiry, source, \
         verified, note) values ('M&M', 'stock_future', 200, '2026-10-01', 'test', true, 'test')",
    )
    .execute(&app.pool)
    .await
    .unwrap();
    let tape = tape(MatrixKind::Stocks, "M&M");
    let (id, first) = replay_of(&app, &ann, "M&M").await;
    let frame = at_or_before(&tape, first);
    let sold = order(&app, &ann, &id, future(NEAR, "sell", 1)).await;
    assert_eq!(sold.status, 200, "{}", sold.text);
    assert_eq!(
        sold.body["price_paise"],
        tape.near[frame].unwrap(),
        "{}",
        sold.text
    );
    assert_eq!(sold.body["quantity"], STOCK_LOT);
    app.stop().await;
}

#[tokio::test]
async fn a_candle_day_refuses_a_future_and_names_the_folder_it_does_not_read() {
    let held = candle_app(Some(&candle_root())).await;
    let opened = open_candles(&held, DAY, "NIFTY").await;
    assert_eq!(opened.status, 201, "{}", opened.text);
    let id = opened.body["replay_id"].as_str().unwrap();
    let refused = order(&held.app, &held.ann, id, future("2026-11-03", "buy", 1)).await;
    let words =
        "the replay's day holds no future: a candle replay does not read the FUTURES folder";
    assert_eq!(
        refusal(&refused, "order_refused"),
        ("no_future".to_string(), words.to_string())
    );
    held.app.stop().await;
}
