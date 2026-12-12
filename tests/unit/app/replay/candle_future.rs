use super::*;
use serde_json::{Value, json};
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::Underlying;
use std::path::Path;
use time::Date;
use time::macros::date;

const OVERLAP: Date = date!(2026 - 10 - 29);
const MINUTES: [i64; 10] = [0, 1, 2, 3, 4, 6, 7, 8, 9, 10];
const NEAR_OPEN: i64 = 2_431_000;
const MID_OPEN: i64 = 2_446_000;
const STEP: i64 = 400;

fn opened(name: &str, date: Date) -> CandleReplayDay {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/OHLC");
    let underlying = Underlying::from_name(name).unwrap();
    let ltp = [Column::Price(PriceField::Ltp)];
    CandleReplayDay::open_index(&root, underlying, date, &ltp).unwrap()
}

fn each(price: impl Fn(i64) -> Option<i64>) -> Value {
    json!(
        MINUTES
            .iter()
            .map(|minute| price(*minute))
            .collect::<Vec<_>>()
    )
}

#[test]
fn a_future_series_holds_each_minute_of_its_expiry_beside_the_days_own_closes() {
    let day = opened("NIFTY", OVERLAP);
    let answer = candle_future_series(&day, Some("2026-11-24")).unwrap();
    let after: Vec<u64> = (0..day.len())
        .map(|f| day.second(f) - day.second(0))
        .collect();
    assert_eq!(answer["after"], json!(after));
    assert_eq!(answer["from_ts"], json!(day.second(0) * 1_000));
    let opening = |m: i64| NEAR_OPEN + STEP * m;
    assert_eq!(answer["value"], each(|m| Some(opening(m) + 40)));
    assert_eq!(answer["open"], each(|m| Some(opening(m))));
    assert_eq!(answer["high"], each(|m| Some(opening(m) + 150)));
    assert_eq!(answer["low"], each(|m| Some(opening(m) - 100)));
    assert_eq!(answer["volume"], json!(vec![1_500; 10]));
    assert_eq!(answer["oi"], each(|m| Some(9_000_000 + m)));
    assert_eq!(answer["symbol"], "NSE:NIFTY26NOVFUT");
    assert_eq!(answer["expiry"], "2026-11-24");
    assert_eq!(answer["source"], "candles");
    assert_eq!(answer["step_seconds"], 60);
}

#[test]
fn a_minute_the_futures_file_lacks_is_unknown_and_never_carried() {
    let day = opened("NIFTY", OVERLAP);
    let answer = candle_future_series(&day, Some("2026-12-29")).unwrap();
    let missing = |m: i64| m == 3 || m == 7;
    let close = |m: i64| (!missing(m)).then_some(MID_OPEN + STEP * m + 40);
    assert_eq!(answer["value"], each(close));
    let volume: Vec<Option<u64>> = MINUTES
        .iter()
        .map(|m| (!missing(*m)).then_some(300))
        .collect();
    assert_eq!(answer["volume"], json!(volume));
}

#[test]
fn a_future_needs_an_expiry_the_days_file_lists() {
    let day = opened("NIFTY", OVERLAP);
    assert_eq!(candle_future_series(&day, None).unwrap_err(), NO_EXPIRY);
    assert_eq!(
        candle_future_series(&day, Some("29-10-2026")).unwrap_err(),
        NO_EXPIRY
    );
    assert_eq!(
        candle_future_series(&day, Some("2026-10-27")).unwrap_err(),
        NOT_IN_FILE
    );
    let spot_only = opened("NIFTY", date!(2018 - 03 - 01));
    assert_eq!(
        candle_future_series(&spot_only, Some("2018-03-29")).unwrap_err(),
        NO_FUTURES_FILE
    );
}

#[test]
fn the_days_futures_are_listed_by_expiry_with_their_symbols() {
    let day = opened("NIFTY", OVERLAP);
    let listed = json!([
        {"expiry": "2026-11-24", "symbol": "NSE:NIFTY26NOVFUT"},
        {"expiry": "2026-12-29", "symbol": "NSE:NIFTY26DECFUT"},
    ]);
    assert_eq!(futures_listed(&day), (listed, Value::Null));
    let spot_only = opened("NIFTY", date!(2018 - 03 - 01));
    let why = json!("no futures file for this day: 1MIN/FUTURES/NSE/NIFTY/2018/2018-03-01.bin.zst");
    assert_eq!(futures_listed(&spot_only), (json!([]), why));
}
