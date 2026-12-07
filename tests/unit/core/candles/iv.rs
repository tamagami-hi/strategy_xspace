use super::CandleIv;
use crate::archive::chain::columns::Side;
use crate::candles::read::read_chain;
use crate::candles::support::{OVERLAP_CHAIN, ohlc, place};

const OPEN: u64 = 1_793_245_500;
const ATM: i64 = 2_420_000;

fn close(minute: u64) -> u64 {
    OPEN + 60 * (minute + 1)
}

fn overlap() -> CandleIv {
    CandleIv::of(&read_chain(&ohlc(), &place(OVERLAP_CHAIN)).unwrap())
}

fn call(minute: f64, k: f64) -> Option<f64> {
    Some((12.5 + 0.25 * k + minute / 64.0) / 100.0)
}

fn put(minute: f64, k: f64) -> Option<f64> {
    Some((13.0 + 0.25 * k - minute / 64.0) / 100.0)
}

#[test]
fn each_candle_s_fyers_iv_is_read_at_its_close_as_a_fraction_by_strike_and_side() {
    let iv = overlap();
    assert_eq!(iv.at(close(0), ATM, Side::Call), call(0.0, 2.0));
    assert_eq!(iv.at(close(0), ATM, Side::Put), put(0.0, 2.0));
    assert_eq!(iv.at(close(9), 2_425_000, Side::Call), call(9.0, 3.0));
    assert_eq!(iv.at(close(10), 2_410_000, Side::Put), put(10.0, 0.0));
}

#[test]
fn an_iv_flag_off_a_missing_candle_or_a_missing_minute_is_unknown() {
    let iv = overlap();
    assert_eq!(iv.at(close(4), 2_415_000, Side::Put), None);
    assert_eq!(iv.at(close(4), 2_415_000, Side::Call), call(4.0, 1.0));
    assert_eq!(iv.at(close(2), 2_410_000, Side::Call), None);
    assert_eq!(iv.at(close(0), 2_430_000, Side::Call), None);
    assert_eq!(iv.at(close(5), ATM, Side::Call), None);
    assert_eq!(iv.at(close(0), 2_421_000, Side::Call), None);
}

#[test]
fn no_iv_is_read_but_at_a_candle_s_close() {
    let iv = overlap();
    for second in [
        close(0) - 15,
        close(0) - 30,
        close(0) - 45,
        close(0) - 60,
        close(0) + 15,
    ] {
        assert_eq!(iv.at(second, ATM, Side::Call), None, "{second}");
    }
}

#[test]
fn its_size_is_its_closes_axis_and_two_cells_a_strike_a_minute() {
    let iv = overlap();
    let cells = 10 * 5 * 2 * std::mem::size_of::<Option<f64>>();
    assert_eq!(iv.heap_bytes(), 10 * 8 + 5 * 8 + cells);
}
