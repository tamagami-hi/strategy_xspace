use super::iv_bench::{Bench, Frame, REFERENCE, priced};
use crate::candles::iv::IvForm;
use crate::greeks::priced::{SIX_DAYS_MS, TWELVE};

const CLOSE: u64 = SIX_DAYS_MS / 1000;
const TWENTY_FIVE: f64 = 0.25;
const MIDDLE: i64 = 2_455_000;
const NEAR_LOWER: i64 = 2_427_000;
const NEAR_UPPER: i64 = 2_483_000;
const NEAR: f64 = 5e-4;

fn steady(second: u64, sigma: f64) -> Frame {
    priced(second, MIDDLE, [sigma; 3])
}

fn spiked_minute() -> Vec<Frame> {
    vec![
        steady(CLOSE - 60, TWELVE),
        steady(CLOSE - 45, TWELVE),
        priced(CLOSE - 30, NEAR_LOWER, [TWENTY_FIVE, TWELVE, TWELVE]),
        steady(CLOSE - 15, TWELVE),
        steady(CLOSE, TWELVE),
    ]
}

fn dipped_minute() -> Vec<Frame> {
    vec![
        steady(CLOSE - 60, TWENTY_FIVE),
        steady(CLOSE - 45, TWENTY_FIVE),
        steady(CLOSE - 30, TWENTY_FIVE),
        priced(CLOSE - 15, NEAR_UPPER, [TWENTY_FIVE, TWENTY_FIVE, TWELVE]),
        steady(CLOSE, TWENTY_FIVE),
    ]
}

fn bench(frames: &[Frame]) -> Bench {
    Bench::new("2026-10-28", &REFERENCE, frames, None).rated()
}

fn assert_near(read: &[Option<f64>], wanted: &[Option<f64>]) {
    assert_eq!(read.len(), wanted.len(), "{read:?}");
    for (at, (read, wanted)) in read.iter().zip(wanted).enumerate() {
        match (read, wanted) {
            (Some(read), Some(wanted)) => assert!((read - wanted).abs() < NEAR, "{at}: {read}"),
            _ => assert_eq!(read, wanted, "{at}"),
        }
    }
}

#[test]
fn black76_frames_reads_atm_iv_at_an_extreme_frame_from_its_own_prices_and_spot() {
    let spiked = bench(&spiked_minute());
    let (twelve, high) = (Some(TWELVE), Some(TWENTY_FIVE));
    let every = spiked.atm_iv(IvForm::Black76Frames);
    assert_near(&every, &[twelve, twelve, high, twelve, twelve]);
    let closes = spiked.atm_iv(IvForm::Black76);
    assert_near(&closes, &[twelve, None, None, None, twelve]);
}

#[test]
fn highest_atm_iv_over_ten_minutes_at_a_close_sees_an_earlier_extreme_frame() {
    let spiked = bench(&spiked_minute());
    let at_close = |form| spiked.read("highest(atm_iv, 10m)", form)[4];
    assert_near(&[at_close(IvForm::Black76Frames)], &[Some(TWENTY_FIVE)]);
    assert_near(&[at_close(IvForm::Black76)], &[Some(TWELVE)]);
}

#[test]
fn lowest_atm_iv_over_ten_minutes_at_a_close_sees_an_earlier_extreme_frame() {
    let dipped = bench(&dipped_minute());
    let at_close = |form| dipped.read("lowest(atm_iv, 10m)", form)[4];
    assert_near(&[at_close(IvForm::Black76Frames)], &[Some(TWELVE)]);
    assert_near(&[at_close(IvForm::Black76)], &[Some(TWENTY_FIVE)]);
}

#[test]
fn black76_frames_still_judges_an_entry_at_close_frames_only() {
    let mut frames = spiked_minute();
    frames.extend([
        steady(CLOSE + 15, TWELVE),
        steady(CLOSE + 30, TWELVE),
        steady(CLOSE + 45, TWELVE),
        steady(CLOSE + 60, TWENTY_FIVE),
    ]);
    let entering = bench(&frames).entering_late_on("atm_iv > 0.2");
    let judged = (CLOSE + 60) as i64;
    for form in [IvForm::Black76Frames, IvForm::Black76] {
        assert_eq!(
            entering.event_seconds(form, "skip_day"),
            [judged],
            "{form:?}"
        );
    }
}
