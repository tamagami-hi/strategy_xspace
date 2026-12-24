use crate::app::TestApp;
use crate::market_candle_days::{CandleApp, candle_app, candle_archive, candle_root, fixtures};
use crate::mcp::{answer, connect_as, refusal};
use reqwest::Method;
use serde_json::{Value, json};
use std::path::Path;
use time::OffsetDateTime;
use time::macros::datetime;

const DAY: &str = "2026-10-29";
const STOCK_DAY: &str = "2024-03-28";
const OPEN: OffsetDateTime = datetime!(2026-10-29 09:15 +05:30);
const STOCK_OPEN: OffsetDateTime = datetime!(2024-03-28 09:15 +05:30);
const SPOT: &str = "IDX:NSE:NIFTY";
const FUTURE: &str = "FUT:NFO:NIFTY:2026-11-24";
const CALL: &str = "OPT:NFO:NIFTY:2026-11-03:2410000:CE";

fn at(open: OffsetDateTime, minute: i64) -> i64 {
    (open.unix_timestamp() + 60 * minute) * 1_000
}

fn prices(open: i64, high: i64, low: i64, close: i64) -> Value {
    json!([open, high, low, close])
}

fn prices_of(bar: &Value) -> Value {
    json!([
        bar["open_paise"],
        bar["high_paise"],
        bar["low_paise"],
        bar["close_paise"]
    ])
}

async fn asked(held: &CandleApp, query: &str) -> (u16, Value) {
    let path = format!("/api/v1/market/bars?{query}");
    let reply = held.app.call(Method::GET, &path, &held.ann, None).await;
    (reply.status, reply.body)
}

async fn candles(held: &CandleApp, key: &str, date: &str, timeframe: &str) -> Value {
    let key = key.replace('&', "%26");
    let query = format!("key={key}&date={date}&timeframe={timeframe}&source=candles");
    let (status, body) = asked(held, &query).await;
    assert_eq!(status, 200, "{query}: {body}");
    assert_eq!(body["source"], "candles");
    body
}

fn bars(answer: &Value) -> &Vec<Value> {
    answer["bars"].as_array().unwrap()
}

#[tokio::test]
async fn an_index_s_minutes_are_the_file_s_and_a_missing_minute_is_missing() {
    let held = candle_app(Some(&candle_root())).await;
    let body = candles(&held, SPOT, DAY, "1m").await;
    let starts: Vec<i64> = bars(&body)
        .iter()
        .map(|bar| (bar["ts"].as_i64().unwrap() - at(OPEN, 0)) / 60_000)
        .collect();
    assert_eq!(starts, [0, 1, 2, 3, 4, 6, 7, 8, 9, 10]);
    let first = json!({
        "ts": at(OPEN, 0), "open_paise": 2_420_000, "high_paise": 2_420_150,
        "low_paise": 2_419_900, "close_paise": 2_420_040, "volume": 0, "oi": null,
        "partial": false, "gapped": 0,
    });
    assert_eq!(bars(&body)[0], first);
    assert_eq!(body["reason"], Value::Null);
    assert_eq!(body["refused_frames"], 0);
    held.app.stop().await;
}

#[tokio::test]
async fn coarser_bars_are_built_from_the_minutes_and_flag_what_they_lack() {
    let held = candle_app(Some(&candle_root())).await;
    let spot = candles(&held, SPOT, DAY, "5m").await;
    let shown: Vec<(i64, Value, i64)> = bars(&spot)
        .iter()
        .map(|bar| {
            let start = (bar["ts"].as_i64().unwrap() - at(OPEN, 0)) / 60_000;
            (start, prices_of(bar), bar["gapped"].as_i64().unwrap())
        })
        .collect();
    let expected = [
        (0, prices(2_420_000, 2_422_150, 2_419_900, 2_422_040), 0),
        (5, prices(2_423_000, 2_424_650, 2_422_900, 2_424_540), 60),
        (10, prices(2_425_000, 2_425_150, 2_424_900, 2_425_040), 240),
    ];
    assert_eq!(shown, expected);
    let future = candles(&held, FUTURE, DAY, "15m").await;
    let whole = json!({
        "ts": at(OPEN, 0), "open_paise": 2_431_000, "high_paise": 2_435_150,
        "low_paise": 2_430_900, "close_paise": 2_435_040, "volume": 15_000,
        "oi": 9_000_010, "partial": false, "gapped": 300,
    });
    assert_eq!(bars(&future), &[whole]);
    let day = candles(&held, SPOT, DAY, "1d").await;
    let whole = json!({
        "ts": at(OPEN, -555), "open_paise": 2_420_000, "high_paise": 2_425_150,
        "low_paise": 2_419_900, "close_paise": 2_425_040, "volume": 0, "oi": null,
        "partial": null, "gapped": null, "built": true,
    });
    assert_eq!(bars(&day), &[whole]);
    held.app.stop().await;
}

#[tokio::test]
async fn a_future_an_option_a_share_and_a_stock_s_contracts_each_have_their_minutes() {
    let held = candle_app(Some(&candle_root())).await;
    let far = candles(&held, "FUT:NFO:NIFTY:2026-12-29", DAY, "1m").await;
    assert_eq!(bars(&far).len(), 8, "minutes 3 and 7 did not trade");
    let call = candles(&held, CALL, DAY, "1m").await;
    assert_eq!(bars(&call).len(), 9, "minute 2 did not trade");
    let first = &bars(&call)[0];
    assert_eq!(prices_of(first), prices(9_000, 9_150, 8_900, 9_040));
    assert_eq!(
        (&first["volume"], &first["oi"]),
        (&json!(75), &json!(50_000))
    );
    let share = candles(&held, "EQ:NSE:RELIANCE", STOCK_DAY, "1m").await;
    let first = &bars(&share)[0];
    assert_eq!(first["ts"], at(STOCK_OPEN, 0));
    assert_eq!(prices_of(first), prices(298_000, 298_150, 297_900, 298_040));
    held.app.stop().await;
    let held = candle_app(Some(&fixtures().join("candles/SIDS"))).await;
    let stock = candles(&held, "SFUT:NFO:M&M:2026-11-24", DAY, "1m").await;
    let first = &bars(&stock)[0];
    let opening = first["open_paise"].as_i64().unwrap();
    let shape = prices(opening, opening + 150, opening - 100, opening + 40);
    assert_eq!(prices_of(first), shape, "{stock}");
    let option = "SOPT:NFO:M&M:2026-11-24:320000:CE";
    let option = candles(&held, option, DAY, "5m").await;
    assert!(!bars(&option).is_empty(), "{option}");
    held.app.stop().await;
}

#[tokio::test]
async fn an_empty_answer_says_what_the_files_hold_instead() {
    let held = candle_app(Some(&candle_root())).await;
    let cases = [
        (
            "OPT:NFO:NIFTY:2026-11-10:2410000:CE",
            DAY,
            "the expiry 2026-11-03 alone",
        ),
        (
            "OPT:NFO:NIFTY:2026-11-03:2500000:CE",
            DAY,
            "strikes from 2410000 to 2430000 paise",
        ),
        (
            "FUT:NFO:NIFTY:2026-10-27",
            DAY,
            "the expiry 2026-11-24, 2026-12-29 alone",
        ),
        (
            SPOT,
            "2026-10-28",
            "no candle of IDX:NSE:NIFTY on 2026-10-28",
        ),
        (FUTURE, "2026-10-28", "on 2026-10-28"),
    ];
    for (key, date, said) in cases {
        let body = candles(&held, key, date, "1m").await;
        assert_eq!(body["bars"], json!([]), "{key}");
        assert_eq!(body["reason"]["code"], "no_candle", "{key}");
        let message = body["reason"]["message"].as_str().unwrap();
        assert!(message.contains(said), "{key}: {message}");
    }
    held.app.stop().await;
}

#[tokio::test]
async fn the_seconds_stay_the_default_and_a_wrong_source_or_file_is_refused() {
    let copy = tempfile::tempdir().unwrap();
    crate::archive::copy_tree(&candle_root(), copy.path());
    let refused = "1MIN/FUTURES/NSE/NIFTY/2026/2026-10-29.bin.zst";
    std::fs::write(copy.path().join(refused), b"not a candle file").unwrap();
    let held = candle_app(Some(copy.path())).await;
    let query = format!("key={SPOT}&date={DAY}&timeframe=5m");
    let seconds = asked(&held, &query).await;
    assert_eq!(
        seconds,
        asked(&held, &format!("{query}&source=derived")).await
    );
    assert_eq!(seconds.1["source"], "derived");
    let first = seconds.1["bars"][0].as_object().unwrap();
    let names: Vec<&str> = first.keys().map(String::as_str).collect();
    let kept = [
        "close_paise",
        "gapped",
        "high_paise",
        "low_paise",
        "open_paise",
        "partial",
        "ts",
        "volume",
    ];
    assert_eq!(names, kept);
    let (status, body) = asked(&held, &format!("{query}&source=ticks")).await;
    assert_eq!(
        (status, &body["error"]["code"]),
        (400, &json!("validation_failed"))
    );
    assert_eq!(body["error"]["details"][0]["path"], "source", "{body}");
    let query = format!("key={FUTURE}&date={DAY}&timeframe=1m&source=candles");
    let (status, body) = asked(&held, &query).await;
    assert_eq!(
        (status, &body["error"]["code"]),
        (422, &json!("source_refused"))
    );
    let message = body["error"]["message"].as_str().unwrap();
    assert!(message.contains(refused), "{message}");
    let query = format!("key={SPOT}&date={DAY}&timeframe=7m&source=candles");
    let (status, body) = asked(&held, &query).await;
    assert_eq!(
        (status, &body["error"]["code"]),
        (400, &json!("bad_timeframe"))
    );
    held.app.stop().await;
}

fn row_of(table: &Value, at: usize) -> Value {
    let columns = table["columns"].as_array().unwrap();
    let values = table["rows"][at].as_array().unwrap();
    let named = columns
        .iter()
        .map(|name| name.as_str().unwrap().to_string());
    Value::Object(named.zip(values.iter().cloned()).collect())
}

#[tokio::test]
async fn claude_reads_the_same_candle_bars_as_the_route() {
    let held = candle_app(Some(Path::new(&candle_root()))).await;
    let client = connect_as(&held.app, "ann", "ann.access").await;
    let route = candles(&held, FUTURE, DAY, "3m").await;
    let ask = json!({"key": FUTURE, "date": DAY, "timeframe": "3m", "source": "candles"});
    let told = answer(&client, "get_bars", ask).await;
    assert_eq!(told["source"], "candles");
    let count = bars(&route).len();
    assert_eq!(told["bars"]["rows"].as_array().unwrap().len(), count);
    for (at, bar) in bars(&route).iter().enumerate() {
        assert_eq!(&row_of(&told["bars"], at), bar);
    }
    let ask = json!({"key": FUTURE, "date": "2026-10-28", "timeframe": "3m", "source": "candles"});
    let none = answer(&client, "get_bars", ask).await;
    assert_eq!(none["reason"]["code"], "no_candle", "{none}");
    let ask = json!({"key": SPOT, "date": DAY, "timeframe": "3m"});
    let seconds = answer(&client, "get_bars", ask).await;
    assert_eq!(seconds["source"], "derived");
    let ask = json!({"key": SPOT, "date": DAY, "timeframe": "3m", "source": "ticks"});
    let refused = refusal(&client, "get_bars", ask).await;
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(message.contains("derived, candles"), "{message}");
    client.cancel().await.unwrap();
    held.app.stop().await;
}

async fn session(held: &CandleApp, exchange: &str, close: &str) {
    sqlx::query(
        "insert into market_sessions (exchange, segment, open, close, effective_from, source, note) \
         values ($1, 'fo', '09:15', $2::time, '2024-01-01', 'a test', 'a test')",
    )
    .bind(exchange)
    .bind(close)
    .execute(&held.app.pool)
    .await
    .unwrap();
}

fn cut(bar: &Value) -> (Value, Value, Value) {
    (
        bar["ts"].clone(),
        bar["partial"].clone(),
        bar["gapped"].clone(),
    )
}

#[tokio::test]
async fn a_spot_s_or_a_share_s_bar_the_session_s_end_cuts_says_so() {
    let held = candle_app(Some(&fixtures().join("candles/RUN_CAS"))).await;
    let day = datetime!(2026-08-10 09:15 +05:30);
    let hours = candles(&held, SPOT, "2026-08-10", "60m").await;
    let flagged: Vec<(Value, Value, Value)> = bars(&hours).iter().map(cut).collect();
    let whole = (0..6).map(|hour| (json!(at(day, 60 * hour)), json!(false), json!(0)));
    let mut expected: Vec<(Value, Value, Value)> = whole.collect();
    expected.push((json!(at(day, 360)), json!(true), json!(600)));
    assert_eq!(flagged, expected);
    held.app.stop().await;
    let held = candle_app(Some(&candle_root())).await;
    let spot = "IDX:BSE:SENSEX";
    let unknown = candles(&held, spot, STOCK_DAY, "60m").await;
    let last = bars(&unknown).last().unwrap();
    assert_eq!(last["partial"], Value::Null, "no session is in force");
    session(&held, "BSE", "15:30").await;
    session(&held, "NSE", "09:45").await;
    let hours = candles(&held, spot, STOCK_DAY, "60m").await;
    let last = cut(bars(&hours).last().unwrap());
    let expected = (json!(at(STOCK_OPEN, 360)), json!(true), json!(0));
    assert_eq!(last, expected);
    let share = candles(&held, "EQ:NSE:RELIANCE", STOCK_DAY, "60m").await;
    let expected = (json!(at(STOCK_OPEN, 0)), json!(true), json!(0));
    assert_eq!(cut(&bars(&share)[0]), expected);
    held.app.stop().await;
}

#[tokio::test]
async fn a_day_whose_session_is_not_over_is_refused_and_says_when_it_is() {
    let (archive, root) = (candle_archive(), candle_root());
    let changes = [
        ("SSP_ARCHIVE_DIR", archive.path().to_str()),
        ("SSP_CANDLES_DIR", root.to_str()),
    ];
    let noon = datetime!(2026-10-29 12:00 +05:30);
    let app = TestApp::start_at(noon, &changes).await;
    let admin = app.admin().await;
    let ann = app.user(&admin, "ann").await;
    let held = CandleApp::holding(app, ann, archive);
    let of = |key: &str, date: &str| format!("key={key}&date={date}&timeframe=1m&source=candles");
    for key in [SPOT, FUTURE, CALL] {
        let (status, body) = asked(&held, &of(key, DAY)).await;
        assert_eq!((status, &body["error"]["code"]), (404, &json!("no_data")));
        let message = body["error"]["message"].as_str().unwrap();
        assert!(message.contains("15:40"), "{message}");
    }
    let (status, body) = asked(&held, &of(SPOT, "2026-10-30")).await;
    assert_eq!((status, &body["error"]["code"]), (404, &json!("no_data")));
    held.app.clock.advance(time::Duration::minutes(219));
    assert_eq!(asked(&held, &of(SPOT, DAY)).await.0, 404);
    held.app.clock.advance(time::Duration::minutes(1));
    let (status, body) = asked(&held, &of(SPOT, DAY)).await;
    assert_eq!((status, bars(&body).len()), (200, 10), "{body}");
    held.app.stop().await;
}
