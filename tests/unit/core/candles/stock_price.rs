use super::StockPrices;
use crate::candles::support::candle_fixtures;
use std::path::PathBuf;
use time::Date;
use time::macros::date;

const DAY: Date = date!(2026 - 10 - 29);
const FIRST_CLOSE: u64 = 1_793_245_560;
const FUTURES: &str = "1MIN/FUTURES/NSE/M_M/2026/2026-10-29.bin.zst";

fn sids() -> PathBuf {
    candle_fixtures().join("SIDS")
}

#[test]
fn the_price_is_the_stock_s_last_equity_close_at_or_before_the_second() {
    let prices = StockPrices::of(&sids(), "M&M").unwrap();
    assert_eq!(prices.last_before(DAY, FIRST_CLOSE), Some(320_040));
    assert_eq!(prices.last_before(DAY, FIRST_CLOSE + 59), Some(320_040));
    assert_eq!(prices.last_before(DAY, FIRST_CLOSE + 60), Some(320_140));
    assert_eq!(prices.last_before(DAY, FIRST_CLOSE + 3_600), Some(320_240));
    assert_eq!(prices.last_before(DAY, FIRST_CLOSE - 1), None);
}

#[test]
fn a_later_day_without_a_file_reads_the_last_close_of_an_earlier_day() {
    let prices = StockPrices::of(&sids(), "M&M").unwrap();
    assert_eq!(prices.last_before(date!(2026 - 11 - 02), 0), Some(320_240));
    assert_eq!(prices.last_before(date!(2026 - 10 - 28), u64::MAX), None);
}

#[test]
fn with_no_equity_candle_the_nearest_future_s_last_close_is_the_price() {
    let root = tempfile::tempdir().unwrap();
    let copied = root.path().join(FUTURES);
    std::fs::create_dir_all(copied.parent().unwrap()).unwrap();
    std::fs::copy(sids().join(FUTURES), &copied).unwrap();
    let prices = StockPrices::of(root.path(), "M&M").unwrap();
    assert_eq!(prices.last_before(DAY, FIRST_CLOSE + 60), Some(321_140));
    assert_eq!(prices.last_before(DAY, FIRST_CLOSE - 1), None);
}

#[test]
fn a_stock_no_file_prices_has_no_price() {
    let prices = StockPrices::of(&sids(), "TCS").unwrap();
    assert_eq!(prices.last_before(DAY, u64::MAX), None);
}
