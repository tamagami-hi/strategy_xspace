use super::*;
use crate::candles::support::{candle_fixtures, ohlc};
use time::macros::date;

const DAY: Date = date!(2026 - 10 - 29);
const OPEN: u64 = 1_793_245_500;

fn read_at(timeframe: Timeframe) -> CandleVix {
    CandleVix::read(&ohlc(), DAY, (timeframe, None), PathOrder::Adverse)
        .unwrap()
        .unwrap()
}

#[test]
fn india_vix_walks_its_own_minute_candle_on_the_minute_grid() {
    let vix = read_at(Timeframe::MINUTE);
    assert_eq!(
        vix.frames()[..4],
        [
            (OPEN + 15, Some(1_250)),
            (OPEN + 30, Some(1_150)),
            (OPEN + 45, Some(1_400)),
            (OPEN + 60, Some(1_290)),
        ]
    );
    assert_eq!(vix.frames().len(), 9 * 4);
}

#[test]
fn a_missing_vix_minute_has_no_frame_and_the_reads_never_look_ahead() {
    let vix = read_at(Timeframe::MINUTE);
    assert_eq!(vix.at_or_before(OPEN + 14), None);
    assert_eq!(vix.at_or_before(OPEN + 59), Some(1_400));
    assert_eq!(vix.first_from(OPEN + 60), Some((OPEN + 60, Some(1_290))));
    assert_eq!(vix.last_before(OPEN + 60), Some(1_400));
    let eighth = OPEN + 8 * 60;
    assert_eq!(vix.first_from(eighth + 1), Some((eighth + 75, Some(1_259))));
    assert_eq!(vix.first_from(OPEN + 11 * 60 + 1), None);
}

#[test]
fn a_minute_india_vix_s_file_lacks_reads_unknown_never_the_minute_before() {
    let eighth = OPEN + 8 * 60;
    let vix = read_at(Timeframe::MINUTE);
    assert_eq!(vix.at_or_before(eighth), Some(1_297));
    for second in [
        eighth + 1,
        eighth + 15,
        eighth + 45,
        eighth + 59,
        eighth + 60,
    ] {
        assert_eq!(vix.at_or_before(second), None, "{second}");
    }
    assert_eq!(vix.at_or_before(eighth + 75), Some(1_259));
    assert_eq!(vix.at_or_before(eighth + 89), Some(1_259));
}

#[test]
fn india_vix_at_five_minutes_walks_the_bar_built_from_its_minutes() {
    let vix = read_at(Timeframe::of_minutes(5).unwrap());
    assert_eq!(
        vix.frames()[..4],
        [
            (OPEN + 75, Some(1_250)),
            (OPEN + 150, Some(1_150)),
            (OPEN + 225, Some(1_404)),
            (OPEN + 300, Some(1_294)),
        ]
    );
}

#[test]
fn a_day_without_india_vix_s_file_has_no_vix() {
    let root = candle_fixtures().join("SIDS");
    let read = CandleVix::read(&root, DAY, (Timeframe::MINUTE, None), PathOrder::Adverse);
    assert_eq!(read.unwrap(), None);
}
