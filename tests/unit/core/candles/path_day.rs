use super::*;
use crate::candles::read::read_chain;
use crate::candles::support::{WIDE_CHAIN, candle_fixtures, path_week, place};
use crate::clock::sources::SourceDays;
use crate::clock::unix_second;
use crate::registry::table::Registry;
use crate::view::View;
use std::mem::size_of;
use std::sync::Arc;
use time::Date;
use time::macros::{date, time};

const MONDAY: Date = date!(2026 - 08 - 31);
const WEDNESDAY: Date = date!(2026 - 09 - 02);
const ATM: usize = 5;
const FRAME_ROW_BYTES: usize = 32;
const SIDE_COLUMNS: usize = 2;
const CELL_BYTES: usize = 4;

fn walked(date: Date, order: PathOrder) -> DayColumns {
    let relative = format!("1MIN/CHAIN/NSE/NIFTY/2026/{date}.bin.zst");
    let day = read_chain(&path_week(), &place(&relative)).unwrap();
    path_columns(&day, Underlying::from_name("NIFTY").unwrap(), order)
}

fn session_open(date: Date) -> u64 {
    unix_second(date, time!(09:15))
}

fn spots(day: &DayColumns, frames: std::ops::Range<usize>) -> Vec<Option<i64>> {
    frames.map(|frame| day.spot(frame)).collect()
}

fn ltp(day: &DayColumns, frame: usize, side: Side, position: usize) -> Option<i64> {
    day.price(frame, side, PriceField::Ltp, position)
}

fn legs(day: &DayColumns, minute: usize, side: Side, position: usize) -> Vec<Option<i64>> {
    (4 * minute..4 * minute + 4)
        .map(|frame| ltp(day, frame, side, position))
        .collect()
}

#[test]
fn each_minute_is_four_frames_at_fifteen_thirty_forty_five_and_sixty_seconds() {
    let day = walked(WEDNESDAY, PathOrder::LowFirst);
    let start = session_open(WEDNESDAY);
    let seconds: Vec<u64> = (0..8).map(|frame| day.second(frame)).collect();
    let expected: Vec<u64> = (1..=8).map(|point| start + 15 * point).collect();
    assert_eq!(seconds, expected);
    assert_eq!(day.len(), 4 * 375);
    assert_eq!(day.timestamp_ms(0), (start + 15) * 1_000);
}

#[test]
fn adverse_walks_the_spot_and_what_no_leg_reads_as_low_first_does() {
    let adverse = walked(WEDNESDAY, PathOrder::Adverse);
    let low_first = walked(WEDNESDAY, PathOrder::LowFirst);
    assert_eq!(spots(&adverse, 0..1500), spots(&low_first, 0..1500));
    for position in 0..11 {
        for minute in 0..375 {
            for side in [Side::Call, Side::Put] {
                let pair = (
                    legs(&adverse, minute, side, position),
                    legs(&low_first, minute, side, position),
                );
                assert_eq!(pair.0, pair.1, "{minute} {side:?} {position}");
            }
        }
    }
}

#[test]
fn under_adverse_each_extreme_frame_holds_every_contracts_own_high_and_low() {
    let day = walked(WEDNESDAY, PathOrder::Adverse);
    let at = |field, side| {
        (0..4)
            .map(|frame| day.price(frame, side, field, ATM))
            .collect::<Vec<_>>()
    };
    assert_eq!(
        at(PriceField::OhlcHigh, Side::Call),
        [None, Some(8_450), Some(8_450), None]
    );
    assert_eq!(
        at(PriceField::OhlcLow, Side::Call),
        [None, Some(7_650), Some(7_650), None]
    );
    assert_eq!(
        at(PriceField::OhlcHigh, Side::Put),
        [None, Some(8_400), Some(8_400), None]
    );
    assert_eq!(
        at(PriceField::OhlcLow, Side::Put),
        [None, Some(7_700), Some(7_700), None]
    );
    let low_first = walked(WEDNESDAY, PathOrder::LowFirst);
    assert!(!low_first.holds(Column::Price(PriceField::OhlcHigh)));
}

#[test]
fn a_frames_point_is_its_place_in_its_minute() {
    let grid = FrameGrid::MINUTE;
    let start = session_open(WEDNESDAY);
    let points: Vec<Option<usize>> = [15, 30, 45, 60, 61, 75]
        .map(|into| grid.point_of(start + into))
        .to_vec();
    assert_eq!(points, [Some(0), Some(1), Some(2), Some(3), None, Some(0)]);
}

#[test]
fn low_first_and_high_first_ignore_the_colour() {
    let low_first = walked(WEDNESDAY, PathOrder::LowFirst);
    assert_eq!(
        spots(&low_first, 4..8),
        [2_520_500, 2_520_000, 2_521_200, 2_520_200].map(Some)
    );
    let high_first = walked(WEDNESDAY, PathOrder::HighFirst);
    assert_eq!(
        spots(&high_first, 0..4),
        [2_520_000, 2_520_800, 2_519_400, 2_520_300].map(Some)
    );
}

#[test]
fn at_the_spots_high_a_call_reads_its_high_and_a_put_its_low() {
    let day = walked(WEDNESDAY, PathOrder::HighFirst);
    assert_eq!(
        legs(&day, 0, Side::Call, ATM),
        [8_000, 8_450, 7_650, 8_150].map(Some)
    );
    assert_eq!(
        legs(&day, 0, Side::Put, ATM),
        [8_000, 7_700, 8_400, 7_880].map(Some)
    );
    assert_eq!(
        legs(&day, 1, Side::Call, ATM),
        [8_500, 8_950, 8_150, 8_350].map(Some)
    );
    assert_eq!(
        legs(&day, 1, Side::Put, ATM),
        [8_000, 7_700, 8_400, 8_120].map(Some)
    );
}

#[test]
fn the_atm_straddle_at_the_spots_high_is_the_calls_high_and_the_puts_low() {
    let ids = Registry::default();
    let days = Arc::new(SourceDays::new(
        WEDNESDAY,
        Some(walked(WEDNESDAY, PathOrder::LowFirst)),
        Vec::new(),
    ));
    let mut view = View::new(days, &ids);
    view.advance(session_open(WEDNESDAY) + 45);
    let high = view.latest().unwrap();
    assert_eq!(high.atm(), Some(ATM));
    assert_eq!(high.straddle(ATM), Some(8_450 + 7_700));
}

#[test]
fn india_vix_walks_its_own_candle_in_the_paths_fixed_order() {
    let vix = |day: &DayColumns| (0..4).map(|frame| day.vix(frame)).collect::<Vec<_>>();
    let high_first = walked(WEDNESDAY, PathOrder::HighFirst);
    assert_eq!(vix(&high_first), [1_300, 1_320, 1_285, 1_290].map(Some));
    for low in [PathOrder::LowFirst, PathOrder::Adverse] {
        assert_eq!(
            vix(&walked(WEDNESDAY, low)),
            [1_300, 1_285, 1_320, 1_290].map(Some)
        );
    }
}

#[test]
fn a_view_holds_nothing_of_a_minute_before_its_open_frame() {
    let ids = Registry::default();
    let days = Arc::new(SourceDays::new(
        WEDNESDAY,
        Some(walked(WEDNESDAY, PathOrder::LowFirst)),
        Vec::new(),
    ));
    let start = session_open(WEDNESDAY);
    let mut view = View::new(days, &ids);
    view.advance(start);
    assert!(view.latest().is_none());
    view.advance(start + 14);
    assert!(view.latest().is_none());
    view.advance(start + 15);
    assert_eq!(view.latest().and_then(|s| s.spot()), Some(2_520_000));
    view.advance(start + 60);
    assert_eq!(view.latest().and_then(|s| s.spot()), Some(2_520_300));
    view.advance(start + 74);
    assert_eq!(view.latest().and_then(|s| s.spot()), Some(2_520_300));
    view.advance(start + 75);
    assert_eq!(view.latest().and_then(|s| s.spot()), Some(2_520_500));
}

#[test]
fn a_missing_candle_is_unknown_at_all_four_frames_while_the_others_are_known() {
    let day = walked(MONDAY, PathOrder::LowFirst);
    assert_eq!(legs(&day, 3, Side::Call, ATM), [None; 4]);
    assert_eq!(
        legs(&day, 3, Side::Put, ATM),
        [8_000, 8_400, 7_700, 7_880].map(Some)
    );
    assert_eq!(
        legs(&day, 3, Side::Call, ATM - 1),
        [13_900, 13_550, 14_350, 14_050].map(Some)
    );
    assert_eq!(
        legs(&day, 2, Side::Call, ATM),
        [9_000, 8_650, 9_450, 9_000].map(Some)
    );
    assert_eq!(legs(&day, 4, Side::Put, ATM), [None; 4]);
}

#[test]
fn a_missing_spot_leaves_every_option_its_extremes_under_a_fixed_order() {
    let low_first = walked(MONDAY, PathOrder::LowFirst);
    assert_eq!(spots(&low_first, 24..28), [None; 4]);
    assert_eq!(
        legs(&low_first, 6, Side::Call, ATM),
        [11_000, 10_650, 11_450, 11_150].map(Some)
    );
}

#[test]
fn a_minute_with_no_chain_frame_has_no_frames() {
    let day = walked(MONDAY, PathOrder::LowFirst);
    let start = session_open(MONDAY);
    assert_eq!(day.len(), 4 * 374);
    assert_eq!(day.at_second(start + 100 * 60), Some(4 * 100 - 1));
    assert_eq!(day.at_second(start + 100 * 60 + 15), None);
    assert_eq!(day.second(4 * 100), start + 101 * 60 + 15);
}

#[test]
fn the_day_holds_its_chains_axis_expiry_and_the_ltp_alone() {
    let day = walked(MONDAY, PathOrder::LowFirst);
    let axis: Vec<i64> = (0..11).map(|k| 2_475_000 + 5_000 * k).collect();
    assert_eq!(day.strikes(0), axis.as_slice());
    assert_eq!(day.expiry_date(), date!(2026 - 09 - 01));
    assert_eq!((day.date(), day.underlying().name()), (MONDAY, "NIFTY"));
    assert!(day.holds(Column::Price(PriceField::Ltp)));
    assert!(!day.holds(Column::Price(PriceField::Bid)));
    assert_eq!(day.refused_frames(), 0);
}

fn expected_bytes(frames: usize, strikes: usize, fields: usize) -> usize {
    let axis = strikes * size_of::<i64>() + 2 * size_of::<u32>();
    frames * (FRAME_ROW_BYTES + strikes * fields * SIDE_COLUMNS * CELL_BYTES) + axis
}

#[test]
fn a_days_bytes_are_its_frames_times_their_row_and_cells_plus_its_axis() {
    let monday = walked(MONDAY, PathOrder::LowFirst);
    assert_eq!(monday.heap_bytes(), expected_bytes(4 * 374, 11, 1));
    let adverse = walked(MONDAY, PathOrder::Adverse);
    assert_eq!(adverse.heap_bytes(), expected_bytes(4 * 374, 11, 3));
    let wide = read_chain(&candle_fixtures().join("OHLC"), &place(WIDE_CHAIN)).unwrap();
    let sensex = path_columns(
        &wide,
        Underlying::from_name("SENSEX").unwrap(),
        PathOrder::LowFirst,
    );
    assert_eq!((sensex.len(), sensex.width(0)), (4 * 375, 101));
    assert_eq!(sensex.heap_bytes(), expected_bytes(4 * 375, 101, 1));
    assert!(sensex.heap_bytes() < 2 * 1024 * 1024);
    let held = path_columns(
        &wide,
        Underlying::from_name("SENSEX").unwrap(),
        PathOrder::Adverse,
    );
    assert_eq!(held.heap_bytes(), expected_bytes(4 * 375, 101, 3));
    assert!(held.heap_bytes() < 4 * 1024 * 1024);
}
