use super::{StockMinutes, walked_matrix};
use crate::archive::chain::columns::PriceField;
use crate::archive::matrix::columns::Leg;
use crate::candles::frame::{Cell, PRESENT};
use crate::candles::path::PathOrder;
use crate::candles::path_day::FrameGrid;
use time::macros::date;

const DAY: time::Date = date!(2026 - 10 - 29);
const START_MS: u64 = 1_793_245_500_000;
const NEXT_MS: u64 = START_MS + 60_000;

fn candle(open: i64, high: i64, low: i64, close: i64) -> Cell {
    Cell {
        flags: PRESENT,
        open,
        high,
        low,
        close,
        ..Cell::default()
    }
}

fn prices(day: &crate::archive::matrix::day::MatrixDay, leg: Leg) -> Vec<Option<i64>> {
    (0..day.len())
        .map(|frame| day.price(frame, 0, leg, PriceField::Ltp))
        .collect()
}

#[test]
fn each_minute_is_four_frames_and_every_leg_walks_the_paths_fixed_order() {
    let minutes = StockMinutes {
        equity: Some([(START_MS, candle(100, 130, 90, 95))].into()),
        futures: vec![
            (
                date!(2026 - 11 - 24),
                [(START_MS, candle(200, 240, 180, 230))].into(),
            ),
            (
                date!(2026 - 12 - 29),
                [(NEXT_MS, candle(300, 310, 290, 305))].into(),
            ),
        ],
        futures_exchange: None,
    };
    let day = walked_matrix(DAY, "M&M", &minutes, PathOrder::LowFirst, FrameGrid::MINUTE);
    let seconds: Vec<u64> = (0..day.len()).map(|frame| day.second(frame)).collect();
    let first = START_MS / 1_000;
    let expected: Vec<u64> = (1..=8).map(|point| first + 15 * point).collect();
    assert_eq!(seconds, expected);
    assert_eq!(
        prices(&day, Leg::Spot),
        [
            Some(100),
            Some(90),
            Some(130),
            Some(95),
            None,
            None,
            None,
            None
        ]
    );
    assert_eq!(
        prices(&day, Leg::FutCurrent),
        [
            Some(200),
            Some(180),
            Some(240),
            Some(230),
            None,
            None,
            None,
            None
        ]
    );
    assert_eq!(
        prices(&day, Leg::FutMid),
        [
            None,
            None,
            None,
            None,
            Some(300),
            Some(290),
            Some(310),
            Some(305)
        ]
    );
    assert_eq!(day.expiry(0, 0, Leg::FutMid), Some(date!(2026 - 12 - 29)));
    assert_eq!(day.expiry(0, 0, Leg::FutFar), None);
}

#[test]
fn a_day_without_its_equity_knows_no_spot() {
    let minutes = StockMinutes {
        equity: None,
        futures: vec![(
            date!(2026 - 11 - 24),
            [(START_MS, candle(200, 240, 180, 190))].into(),
        )],
        futures_exchange: None,
    };
    let day = walked_matrix(DAY, "M&M", &minutes, PathOrder::LowFirst, FrameGrid::MINUTE);
    assert_eq!(prices(&day, Leg::Spot), [None, None, None, None]);
    assert_eq!(
        prices(&day, Leg::FutCurrent),
        [Some(200), Some(180), Some(240), Some(190)]
    );
}

#[test]
fn under_adverse_each_extreme_frame_holds_every_legs_own_high_and_low() {
    let minutes = StockMinutes {
        equity: Some([(START_MS, candle(100, 130, 90, 95))].into()),
        futures: vec![(
            date!(2026 - 11 - 24),
            [(START_MS, candle(200, 240, 180, 230))].into(),
        )],
        futures_exchange: None,
    };
    let day = walked_matrix(DAY, "M&M", &minutes, PathOrder::Adverse, FrameGrid::MINUTE);
    let read = |leg, field| {
        (0..day.len())
            .map(|frame| day.price(frame, 0, leg, field))
            .collect::<Vec<_>>()
    };
    assert_eq!(prices(&day, Leg::Spot), [100, 90, 130, 95].map(Some));
    assert_eq!(
        read(Leg::Spot, PriceField::OhlcHigh),
        [None, Some(130), Some(130), None]
    );
    assert_eq!(
        read(Leg::Spot, PriceField::OhlcLow),
        [None, Some(90), Some(90), None]
    );
    assert_eq!(
        read(Leg::FutCurrent, PriceField::OhlcHigh),
        [None, Some(240), Some(240), None]
    );
    assert_eq!(
        read(Leg::FutCurrent, PriceField::OhlcLow),
        [None, Some(180), Some(180), None]
    );
}
