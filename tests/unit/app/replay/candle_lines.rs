use super::*;
use crate::replay::candle_bars::iv_of;
use ssp_core::archive::chain::columns::{Column, PriceField, Side};
use ssp_core::archive::layout::Underlying;
use ssp_core::exchange::Exchange;
use ssp_core::tables::{RiskFreeRateRow, Segment, SessionRow};
use ssp_core::view::View;
use std::path::{Path, PathBuf};
use time::Date;
use time::macros::{date, time};

const OVERLAP: Date = date!(2026 - 10 - 29);
const NO_CALL_AT_MINUTE_TWO: i64 = 2_410_000;
const LTP: [Column; 1] = [Column::Price(PriceField::Ltp)];
const STRIKES: [i64; 5] = [2_410_000, 2_415_000, 2_420_000, 2_425_000, 2_430_000];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/candles/OHLC")
}

fn opened(date: Date) -> CandleReplayDay {
    let nifty = Underlying::from_name("NIFTY").unwrap();
    CandleReplayDay::open_index(&root(), nifty, date, &LTP).unwrap()
}

#[test]
fn only_a_chain_day_asks_for_a_candle_line() {
    let day = opened(OVERLAP);
    let asked = candle_line_asked(&day, "atm_straddle_vwap", None);
    assert_eq!(asked, Some(Ok(CandleLine::Vwap(VwapAsked::AtmStraddle))));
    let refused = candle_line_asked(&day, "ce_iv", None).unwrap().unwrap_err();
    assert_eq!(refused.0, "strike_paise");
    assert!(candle_line_asked(&day, "spot", None).is_none());
    let spot_only = opened(date!(2018 - 03 - 01));
    assert!(candle_line_asked(&spot_only, "atm_iv", None).is_none());
    let stock =
        CandleReplayDay::open_stock(&root(), "M&M", date!(2024 - 03 - 28), &LTP, None).unwrap();
    assert!(candle_line_asked(&stock, "atm_iv", None).is_none());
}

#[test]
fn a_minute_with_one_leg_unpriced_leaves_the_vwap_as_it_was() {
    let day = opened(OVERLAP);
    let asked = VwapAsked::Straddle {
        strike: NO_CALL_AT_MINUTE_TWO,
    };
    assert_eq!(bar_at(&day, 2, asked).price, None);
    let answer = candle_vwap_view(&day, asked);
    assert_eq!(answer["value"][2], answer["value"][1]);
    assert_eq!(answer["worked_from"], "minutes");
}

fn rows() -> (Vec<RiskFreeRateRow>, Vec<SessionRow>) {
    let rate = RiskFreeRateRow {
        id: 7,
        effective_from: date!(2024 - 01 - 01),
        rate_ppb: 55_000_000,
    };
    let session = SessionRow {
        id: 0,
        exchange: Exchange::Nse,
        segment: Segment::Fo,
        open: time!(09:15),
        close: time!(15:30),
        expiring_index_close: None,
        effective_from: date!(2024 - 01 - 01),
        verified: false,
        on_date: None,
    };
    (vec![rate], vec![session])
}

fn worked_by_frame(day: &CandleReplayDay, of: IvOf, pricing: Pricing<'_>) -> Value {
    let mut view = View::new(day.days());
    view.advance(day.second(day.len() - 1));
    let worked: Vec<(Result<f64, &str>, Option<i64>)> = (0..day.len())
        .map(|frame| {
            let snapshot = view.at(day.second(frame)).unwrap();
            let atm = snapshot.atm().map(|position| snapshot.strikes()[position]);
            (iv_of(&snapshot, of, pricing), atm)
        })
        .collect();
    let value: Vec<Option<i64>> = worked
        .iter()
        .map(|(iv, _)| iv.as_ref().ok().map(|iv| (iv * 10_000.0).round() as i64))
        .collect();
    let unknown: Vec<Option<&str>> = worked.iter().map(|(iv, _)| iv.err()).collect();
    let strike: Vec<Option<i64>> = worked.iter().map(|(_, atm)| *atm).collect();
    json!({ "value": value, "unknown": unknown, "strike": strike })
}

#[test]
fn an_iv_lines_closes_causes_and_strikes_are_what_they_were_byte_for_byte() {
    let day = opened(OVERLAP);
    let (rates, sessions) = rows();
    let pricing = Pricing {
        rates: &rates,
        sessions: &sessions,
    };
    let mut asked = vec![IvOf::Atm];
    for side in [Side::Call, Side::Put] {
        asked.extend(STRIKES.map(|strike| IvOf::Option { side, strike }));
    }
    for of in asked {
        let now = candle_iv_view(&day, of, pricing);
        let was = worked_by_frame(&day, of, pricing);
        assert_eq!(now["value"].to_string(), was["value"].to_string(), "{of:?}");
        assert_eq!(
            now["unknown"].to_string(),
            was["unknown"].to_string(),
            "{of:?}"
        );
        let strike = if of == IvOf::Atm {
            was["strike"].clone()
        } else {
            Value::Null
        };
        assert_eq!(now["strike"], strike, "{of:?}");
        assert_eq!(now["worked_from"], "minutes");
        let opens = now["open"].as_array().map(Vec::len);
        assert_eq!(opens, Some(day.len()), "{of:?}");
    }
    let atm = candle_iv_view(&day, IvOf::Atm, pricing);
    let known = |field: &str| {
        atm[field]
            .as_array()
            .unwrap()
            .iter()
            .filter(|iv| iv.is_i64())
            .count()
    };
    assert!(known("value") > 0, "{atm}");
    let mut ranged = 0;
    for minute in 0..day.len() {
        let [open, high, low, close] =
            ["open", "high", "low", "value"].map(|field| atm[field][minute].as_i64());
        if let (Some(open), Some(high), Some(low), Some(close)) = (open, high, low, close) {
            assert!(
                low <= open.min(close) && high >= open.max(close),
                "{minute}: {atm}"
            );
            ranged += usize::from(high > low);
        }
    }
    assert!(ranged > 0, "{atm}");
}
