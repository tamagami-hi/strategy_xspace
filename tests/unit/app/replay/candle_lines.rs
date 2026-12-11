use super::*;
use ssp_core::archive::chain::columns::{Column, PriceField};
use ssp_core::archive::layout::Underlying;
use std::path::{Path, PathBuf};
use time::Date;
use time::macros::date;

const OVERLAP: Date = date!(2026 - 10 - 29);
const NO_CALL_AT_MINUTE_TWO: i64 = 2_410_000;
const LTP: [Column; 1] = [Column::Price(PriceField::Ltp)];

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
    let stock = CandleReplayDay::open_stock(&root(), "M&M", date!(2024 - 03 - 28), &LTP).unwrap();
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
