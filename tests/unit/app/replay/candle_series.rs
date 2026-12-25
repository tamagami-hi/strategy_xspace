use super::*;
use crate::replay::series::series_view;
use serde_json::json;
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::Underlying;
use ssp_core::candles::iv::close_iv;
use ssp_core::exchange::Exchange;
use ssp_core::greeks::{PriceBasis, frame_pricing_by};
use ssp_core::market_table::minutes::Pricing;
use ssp_core::tables::{RiskFreeRateRow, Segment, SessionRow};
use ssp_core::view::View;
use std::path::Path;
use time::Date;
use time::macros::{date, time};

const OVERLAP: Date = date!(2026 - 10 - 29);
const MINUTES: [u64; 10] = [0, 1, 2, 3, 4, 6, 7, 8, 9, 10];
const STRIKES: [i64; 5] = [2_410_000, 2_415_000, 2_420_000, 2_425_000, 2_430_000];
const CLOSE_OVER_OPEN: i64 = 40;

fn nifty() -> Underlying {
    Underlying::from_name("NIFTY").unwrap()
}

fn rows() -> (Vec<RiskFreeRateRow>, Vec<SessionRow>) {
    let rate = RiskFreeRateRow {
        id: 7,
        effective_from: date!(2024 - 01 - 01),
        rate_ppb: 55_000_000,
    };
    let session = |exchange| SessionRow {
        id: 0,
        exchange,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date!(2024 - 01 - 01),
        verified: false,
        on_date: None,
    };
    (
        vec![rate],
        vec![session(Exchange::Nse), session(Exchange::Bse)],
    )
}

fn pricing<'a>(rates: &'a [RiskFreeRateRow], sessions: &'a [SessionRow]) -> Pricing<'a> {
    Pricing { rates, sessions }
}

fn opened(name: &str, date: Date) -> CandleReplayDay {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/OHLC");
    let underlying = Underlying::from_name(name).unwrap();
    let ltp = [Column::Price(PriceField::Ltp)];
    CandleReplayDay::open_index(&root, underlying, date, &ltp).unwrap()
}

fn spot_open(minute: u64) -> i64 {
    2_420_000 + 500 * minute as i64
}

fn call_open(minute: u64, k: usize) -> i64 {
    9_000 - 2_000 * k as i64 + 10 * minute as i64
}

fn put_open(minute: u64, k: usize) -> i64 {
    1_000 + 2_000 * k as i64 - 10 * minute as i64
}

#[test]
fn a_spot_series_holds_each_closed_candle_with_its_symbol() {
    let day = opened("NIFTY", OVERLAP);
    let answer = candle_series(&day, "spot", None).unwrap();
    let after: Vec<u64> = MINUTES.iter().map(|minute| minute * 60).collect();
    assert_eq!(answer["after"], json!(after));
    assert_eq!(answer["from_ts"], json!(day.second(0) * 1_000));
    let closes: Vec<i64> = MINUTES
        .iter()
        .map(|m| spot_open(*m) + CLOSE_OVER_OPEN)
        .collect();
    let highs: Vec<i64> = MINUTES.iter().map(|m| spot_open(*m) + 150).collect();
    let lows: Vec<i64> = MINUTES.iter().map(|m| spot_open(*m) - 100).collect();
    let opens: Vec<i64> = MINUTES.iter().map(|m| spot_open(*m)).collect();
    assert_eq!(answer["value"], json!(closes));
    assert_eq!(answer["open"], json!(opens));
    assert_eq!(answer["high"], json!(highs));
    assert_eq!(answer["low"], json!(lows));
    assert_eq!(answer["volume"], json!(vec![0; 10]));
    assert_eq!(answer["oi"], json!(vec![Value::Null; 10]));
    assert_eq!(answer["symbol"], "NSE:NIFTY50-INDEX");
    assert_eq!(answer["source"], "candles");
    assert_eq!(answer["step_seconds"], 60);
}

#[test]
fn vix_is_null_in_the_minute_its_candle_is_missing() {
    let day = opened("NIFTY", OVERLAP);
    let answer = candle_series(&day, "vix", None).unwrap();
    let closes: Vec<Value> = MINUTES
        .iter()
        .map(|m| match m {
            8 => Value::Null,
            m => json!(1_250 + *m as i64 + CLOSE_OVER_OPEN),
        })
        .collect();
    assert_eq!(answer["value"], json!(closes));
    assert_eq!(answer["symbol"], "NSE:INDIAVIX-INDEX");
}

#[test]
fn a_leg_is_null_where_it_has_no_candle_or_its_flag_is_off() {
    let day = opened("NIFTY", OVERLAP);
    let call = candle_series(&day, "ce", Some(STRIKES[0])).unwrap();
    let closes: Vec<Value> = MINUTES
        .iter()
        .map(|m| match m {
            2 => Value::Null,
            m => json!(call_open(*m, 0) + CLOSE_OVER_OPEN),
        })
        .collect();
    assert_eq!(call["value"], json!(closes));
    assert_eq!(call["open"][2], Value::Null);
    assert_eq!(call["volume"][2], Value::Null);
    assert_eq!(call["symbol"], Value::Null);
    let minute: u64 = 1;
    assert_eq!(call["volume"][1], json!(75 * (1 + minute % 4)));
    assert_eq!(call["oi"][1], json!(50_000 + 75));
    let put = candle_series(&day, "pe", Some(STRIKES[4])).unwrap();
    assert_eq!(put["oi"][3], Value::Null);
    assert_eq!(put["oi"][4], json!(40_000 + 4_000 + 50 * 4));
    assert_eq!(put["value"][3], json!(put_open(3, 4) + CLOSE_OVER_OPEN));
}

fn bar_at(answer: &Value, minute: usize) -> [Value; 4] {
    ["open", "high", "low", "value"].map(|field| answer[field][minute].clone())
}

#[test]
fn a_straddle_is_a_candle_of_both_legs_paired_point_by_point_and_null_when_either_is() {
    let day = opened("NIFTY", OVERLAP);
    let straddle = candle_series(&day, "straddle", Some(STRIKES[0])).unwrap();
    let both = |m: u64| call_open(m, 0) + put_open(m, 0) + 2 * CLOSE_OVER_OPEN;
    assert_eq!(straddle["value"][0], json!(both(0)));
    assert_eq!(straddle["value"][2], Value::Null);
    assert_eq!(straddle["source"], "candles");
    assert_eq!(straddle["step_seconds"], 60);
    let opened_at = call_open(0, 0) + put_open(0, 0);
    assert_eq!(
        bar_at(&straddle, 0),
        [opened_at, both(0), opened_at, both(0)].map(|paise| json!(paise))
    );
    assert_eq!(
        bar_at(&straddle, 2),
        [Value::Null, Value::Null, Value::Null, Value::Null]
    );
    let atm = candle_series(&day, "atm_straddle", None).unwrap();
    let strikes: Vec<i64> = MINUTES
        .iter()
        .map(|m| {
            let spot = spot_open(*m) + CLOSE_OVER_OPEN;
            let nearest = STRIKES.iter().min_by_key(|strike| (spot - **strike).abs());
            *nearest.unwrap()
        })
        .collect();
    assert_eq!(atm["strike"], json!(strikes));
    let k = STRIKES
        .iter()
        .position(|strike| *strike == strikes[0])
        .unwrap();
    let atm_close = call_open(0, k) + put_open(0, k) + 2 * CLOSE_OVER_OPEN;
    assert_eq!(atm["value"][0], json!(atm_close));
    let atm_open = call_open(0, k) + put_open(0, k);
    assert_eq!(
        bar_at(&atm, 0),
        [atm_open, atm_close, atm_open, atm_close].map(|paise| json!(paise))
    );
}

#[test]
fn a_straddles_closes_and_strikes_are_what_they_were_byte_for_byte() {
    let day = opened("NIFTY", OVERLAP);
    let days = day.days();
    let chain = days.chain().unwrap();
    let mut asked: Vec<(&str, Option<i64>, Of)> = STRIKES
        .iter()
        .map(|strike| ("straddle", Some(*strike), Of::Straddle { strike: *strike }))
        .collect();
    asked.push(("atm_straddle", None, Of::AtmStraddle));
    for (of, strike, before) in asked {
        let now = candle_series(&day, of, strike).unwrap();
        let was = series_view(chain, &before);
        assert!(was["value"].as_array().unwrap().iter().any(Value::is_i64));
        for field in ["from_ts", "after", "value", "strike"] {
            let (now, was) = (now[field].to_string(), was[field].to_string());
            assert_eq!(now, was, "{of} {strike:?} {field}");
        }
    }
}

#[test]
fn a_spot_only_day_has_no_legs_and_no_iv_or_vwap_lines() {
    let day = opened("NIFTY", OVERLAP);
    let refused = candle_series(&day, "ce", Some(1)).unwrap_err();
    assert_eq!(refused.0, "strike_paise");
    let spot_only = opened("NIFTY", date!(2018 - 03 - 01));
    for of in [
        "ce",
        "pe",
        "straddle",
        "atm_straddle",
        "atm_iv",
        "ce_iv",
        "pe_iv",
        "straddle_vwap",
        "atm_straddle_vwap",
    ] {
        let refused = candle_series(&spot_only, of, Some(STRIKES[0])).unwrap_err();
        assert_eq!(refused, ("of", "no chain file for this day"), "{of}");
    }
    let vix = candle_series(&spot_only, "vix", None).unwrap();
    assert_eq!(vix["symbol"], "NSE:INDIAVIX-INDEX");
    assert!(vix["value"][0].is_i64(), "{vix}");
    assert!(candle_series(&spot_only, "nothing", None).is_err());
}

#[test]
fn the_chain_is_the_frame_closed_by_the_second_with_its_candles() {
    let day = opened("NIFTY", OVERLAP);
    let (rates, sessions) = rows();
    let pricing = pricing(&rates, &sessions);
    let between = day.second(1) - 1;
    let chain = candle_chain(&day, nifty(), between, pricing).unwrap();
    assert_eq!(chain["ts"], json!(day.second(0) * 1_000));
    assert_eq!(chain["spot_paise"], json!(spot_open(0) + CLOSE_OVER_OPEN));
    assert_eq!(chain["source"], "candles");
    assert_eq!(chain["greeks_source"], "fyers_or_computed");
    assert_eq!(chain["step_seconds"], 60);
    assert_eq!(chain["expiry"], "2026-11-03");
    assert_eq!(chain["forward_paise"], Value::Null);
    assert_eq!(chain["risk_free_rate_ppb"], Value::Null);
    let first = &chain["strikes"][0];
    assert_eq!(first["strike_paise"], STRIKES[0]);
    let call = &first["ce"];
    assert_eq!(call["ltp_paise"], json!(call_open(0, 0) + CLOSE_OVER_OPEN));
    assert_eq!(call["open_paise"], json!(call_open(0, 0)));
    assert_eq!(call["high_paise"], json!(call_open(0, 0) + 150));
    assert_eq!(call["low_paise"], json!(call_open(0, 0) - 100));
    assert_eq!(call["key"], "OPT:NFO:NIFTY:2026-11-03:2410000:CE");
    assert_eq!(first["pe"]["key"], "OPT:NFO:NIFTY:2026-11-03:2410000:PE");
    for unknown in ["bid_paise", "ask_paise", "greeks_unknown"] {
        assert_eq!(call[unknown], Value::Null, "{unknown}");
    }
    assert_eq!(call["iv"], json!(0.125));
    assert_eq!(call["delta"], json!(0.75));
    let missing = candle_chain(&day, nifty(), day.second(2), pricing).unwrap();
    let empty = &missing["strikes"][0]["ce"];
    for field in ["ltp_paise", "volume", "oi", "iv", "delta", "greeks_unknown"] {
        assert_eq!(empty[field], Value::Null, "{field}");
    }
    assert!(candle_chain(&day, nifty(), day.second(0) - 1, pricing).is_none());
}

#[test]
fn a_stocks_candle_day_serves_its_spot_alone() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/OHLC");
    let ltp = [Column::Price(PriceField::Ltp)];
    let day = CandleReplayDay::open_stock(&root, "M&M", date!(2024 - 03 - 28), &ltp, None).unwrap();
    let spot = candle_series(&day, "spot", None).unwrap();
    assert_eq!(spot["symbol"], "NSE:M&M-EQ");
    assert_eq!(spot["value"][0], 195_000 + CLOSE_OVER_OPEN);
    assert_eq!(spot["volume"][0], 1_000);
    for of in ["vix", "ce", "straddle"] {
        let refused = candle_series(&day, of, None).unwrap_err();
        assert_eq!(refused, ONLY_ITS_SPOT, "{of}");
    }
    assert_eq!(
        candle_series(&day, "atm_iv", None).unwrap_err(),
        ONLY_ITS_SPOT
    );
}

fn black76(
    day: &CandleReplayDay,
    frame: usize,
    side: Side,
    k: usize,
    pricing: Pricing,
) -> [f64; 2] {
    let mut view = View::new(day.days());
    view.advance(day.second(frame));
    let snapshot = view.latest().unwrap();
    let iv = close_iv(&snapshot, side, k, pricing).unwrap();
    let basis = PriceBasis::Close;
    let priced = frame_pricing_by(&snapshot, pricing.rates, pricing.sessions, basis).unwrap();
    [iv, priced.greeks(&snapshot, side, k).unwrap().delta]
}

fn marks(side: &Value) -> [Value; 2] {
    [side["iv_computed"].clone(), side["delta_computed"].clone()]
}

#[test]
fn from_the_first_of_september_a_candle_without_fyers_greeks_shows_them_computed() {
    let day = opened("NIFTY", OVERLAP);
    let (rates, sessions) = rows();
    let pricing = pricing(&rates, &sessions);
    let chain = candle_chain(&day, nifty(), day.second(0), pricing).unwrap();
    let computed = &chain["strikes"][4]["ce"];
    let [iv, delta] = black76(&day, 0, Side::Call, 4, pricing);
    assert_eq!(
        [computed["iv"].clone(), computed["delta"].clone()],
        [json!(iv), json!(delta)]
    );
    assert_eq!(marks(computed), [json!(true), json!(true)]);
    assert_eq!(computed["greeks_unknown"], Value::Null);
    assert_eq!(
        marks(&chain["strikes"][0]["ce"]),
        [json!(false), json!(false)]
    );
    let no_iv = &candle_chain(&day, nifty(), day.second(4), pricing).unwrap()["strikes"][1]["pe"];
    let [iv, _] = black76(&day, 4, Side::Put, 1, pricing);
    assert_eq!(
        [no_iv["iv"].clone(), no_iv["delta"].clone()],
        [json!(iv), json!(-0.375)]
    );
    assert_eq!(marks(no_iv), [json!(true), json!(false)]);
    assert_eq!(no_iv["greeks_unknown"], Value::Null);
}

#[test]
fn where_black76_cannot_price_a_candle_the_cause_is_named() {
    let day = opened("NIFTY", OVERLAP);
    let (_, sessions) = rows();
    let chain = candle_chain(&day, nifty(), day.second(0), pricing(&[], &sessions)).unwrap();
    let unpriced = &chain["strikes"][4]["ce"];
    assert_eq!(
        [unpriced["iv"].clone(), unpriced["delta"].clone()],
        [Value::Null, Value::Null]
    );
    assert_eq!(unpriced["greeks_unknown"], "no_risk_free_rate");
    assert_eq!(marks(unpriced), [json!(false), json!(false)]);
    assert_eq!(chain["strikes"][0]["ce"]["iv"], json!(0.125));
}

#[test]
fn before_the_first_of_september_a_candle_without_fyers_greeks_shows_them_computed_too() {
    let day = opened("SENSEX", date!(2024 - 03 - 28));
    let (rates, sessions) = rows();
    let sensex = Underlying::from_name("SENSEX").unwrap();
    let pricing = pricing(&rates, &sessions);
    let chain = candle_chain(&day, sensex, day.second(0), pricing).unwrap();
    assert_eq!(chain["greeks_source"], "fyers_or_computed");
    let traded = &chain["strikes"][0]["ce"];
    assert!(traded["ltp_paise"].is_i64(), "{traded}");
    let [iv, delta] = black76(&day, 0, Side::Call, 0, pricing);
    assert_eq!(
        [traded["iv"].clone(), traded["delta"].clone()],
        [json!(iv), json!(delta)]
    );
    assert_eq!(traded["greeks_unknown"], Value::Null);
    assert_eq!(marks(traded), [json!(true), json!(true)]);
    let near = &chain["strikes"][50]["ce"];
    assert!(near["iv"].is_f64(), "{near}");
    assert_eq!(marks(near), [json!(false), json!(false)]);
}
