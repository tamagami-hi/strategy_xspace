use super::iv_bench::{Bench, Frame, REFERENCE, priced};
use crate::candles::iv::{CandleIv, IvForm};
use crate::candles::read::read_chain;
use crate::candles::support::{OVERLAP_CHAIN, ohlc, place};
use crate::greeks::priced::{SIX_DAYS_MS, TWELVE};

const OPEN_29: u64 = 1_793_245_500;
const OVERLAP: [i64; 5] = [2_410_000, 2_415_000, 2_420_000, 2_425_000, 2_430_000];

fn overlap_frames() -> Vec<Frame> {
    let spots = [
        2_420_000, 2_419_900, 2_420_150, 2_420_040, 2_420_500, 2_420_400, 2_424_600, 2_424_000,
    ];
    spots
        .iter()
        .enumerate()
        .map(|(at, spot)| Frame {
            second: OPEN_29 + 15 * (at as u64 + 1),
            spot: *spot,
            calls: vec![9_000; 5],
            puts: vec![1_000; 5],
        })
        .collect()
}

fn fyers_bench() -> Bench {
    let iv = CandleIv::of(&read_chain(&ohlc(), &place(OVERLAP_CHAIN)).unwrap());
    Bench::new("2026-10-29", &OVERLAP, &overlap_frames(), Some(iv))
}

fn reference_frames(seconds: &[u64]) -> Vec<Frame> {
    let at = |second| priced(second, 2_455_000, [TWELVE; 3]);
    seconds.iter().copied().map(at).collect()
}

fn mean(call: f64, put: f64) -> Option<f64> {
    Some((call / 100.0 + put / 100.0) / 2.0)
}

#[test]
fn fyers_atm_iv_is_its_pair_s_iv_at_the_close_with_the_atm_from_the_spot_s_close() {
    let read = fyers_bench().atm_iv(IvForm::Fyers);
    let first = mean(12.5 + 0.5, 13.0 + 0.5);
    let second = mean(12.5 + 0.75 + 1.0 / 64.0, 13.0 + 0.75 - 1.0 / 64.0);
    let wanted = [None, None, None, first, None, None, None, second];
    assert_eq!(read, wanted);
}

#[test]
fn black76_atm_iv_is_worked_from_the_closes_at_a_close_frame_only() {
    let close = SIX_DAYS_MS / 1000;
    let bench = Bench::new(
        "2026-10-28",
        &REFERENCE,
        &reference_frames(&[close - 15, close]),
        None,
    )
    .rated();
    let read = bench.atm_iv(IvForm::Black76);
    assert_eq!(read[0], None);
    let at_close = read[1].unwrap();
    assert!((at_close - TWELVE).abs() < 5e-4, "{at_close}");
}

#[test]
fn black76_and_black76_frames_with_no_rate_in_force_are_unknown_and_said_once_a_day() {
    let close = SIX_DAYS_MS / 1000;
    let seconds = [close, close + 15, close + 30, close + 45, close + 60];
    let bench = Bench::new("2026-10-28", &REFERENCE, &reference_frames(&seconds), None);
    for form in [IvForm::Black76, IvForm::Black76Frames] {
        assert_eq!(bench.atm_iv(form), [None; 5], "{form:?}");
        assert_eq!(bench.rate_reports(form), 1, "{form:?}");
    }
    assert_eq!(fyers_bench().rate_reports(IvForm::Fyers), 0);
}

#[test]
fn atm_iv_prices_its_frame_once() {
    let close = SIX_DAYS_MS / 1000;
    let bench = Bench::new("2026-10-28", &REFERENCE, &reference_frames(&[close]), None).rated();
    for form in [IvForm::Black76, IvForm::Black76Frames] {
        let (iv, pricings) = bench.atm_iv_pricings(form);
        assert_eq!(pricings, 1, "{form:?}");
        let iv = iv.unwrap();
        assert!((iv - TWELVE).abs() < 5e-4, "{form:?} {iv}");
    }
}
