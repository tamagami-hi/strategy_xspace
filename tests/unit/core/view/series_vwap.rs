use super::*;
use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::registry::table::Registry;
use std::num::NonZeroU16;
use std::sync::Arc;
use time::macros::{date, time};

const DATE: Date = date!(2026 - 11 - 27);
const STRIKE: i64 = 2_420_000;
const MILLIS: u64 = 1_000;

const FRAMES: [(u64, i64, u64); 8] = [
    (0, 10_000, 100),
    (59, 10_200, 150),
    (119, 10_400, 160),
    (179, 10_600, 180),
    (239, 11_000, 180),
    (299, 11_200, 230),
    (300, 99_999, 999_999),
    (359, 12_000, 1_000_000),
];

fn open() -> u64 {
    unix_second(DATE, BAR_ORIGIN)
}

fn day() -> Arc<DayColumns> {
    let identity = ChainIdentity {
        underlying: Underlying::from_name("NIFTY").unwrap(),
        date: DATE,
        expiry_date: date!(2026 - 12 - 01),
        axis_untrusted: false,
        duplicates: 0,
        refused_frames: 0,
    };
    let axis = [STRIKE];
    let axes = vec![axis.as_slice(); FRAMES.len()];
    let rows = FRAMES
        .iter()
        .enumerate()
        .map(|(at, (offset, _, _))| ((open() + offset) * MILLIS + 300, at as u32));
    let columns = [
        Column::Price(PriceField::Ltp),
        Column::Quantity(QuantityField::Volume),
    ];
    let mut assembly = DayAssembly::new(identity, &columns, rows, &axes);
    assembly.allocate();
    for (at, (_, ltp, volume)) in FRAMES.iter().enumerate() {
        assembly.set_spot(at, Some(STRIKE));
        for side in [Side::Call, Side::Put] {
            assembly.set_price(at, side, PriceField::Ltp, 0, Some(*ltp));
            assembly.set_quantity(at, side, QuantityField::Volume, 0, *volume);
        }
    }
    Arc::new(assembly.finish())
}

fn minutes(count: u16) -> Timeframe {
    Timeframe::Minutes(NonZeroU16::new(count).unwrap())
}

fn call() -> PriceSeries {
    PriceSeries::Option {
        side: Side::Call,
        strike_paise: STRIKE,
    }
}

#[test]
fn one_and_five_minute_bars_read_the_same_minute_stamp_at_a_common_close() {
    let ids = Registry::default();
    let mut view = View::new(day(), &ids);
    let one = view.track_bars(call(), minutes(1), time!(15:30), 0);
    let five = view.track_bars(call(), minutes(5), time!(15:30), 0);
    view.advance(open() + 300);
    let worked = (10_400.0 * 10.0 + 10_600.0 * 20.0 + 11_200.0 * 50.0) / 80.0;
    assert_eq!(view.vwap_by(one, open() + 300), Some(worked));
    assert_eq!(view.vwap_by(five, open() + 300), Some(worked));
    assert_eq!(
        view.vwap_by(one, open() + 240),
        Some((10_400.0 * 10.0 + 10_600.0 * 20.0) / 30.0)
    );
    assert_eq!(view.vwap_by(one, open() + 60), None);
}

#[test]
fn a_stamp_is_read_no_later_than_the_views_second() {
    let ids = Registry::default();
    let mut view = View::new(day(), &ids);
    let one = view.track_bars(call(), minutes(1), time!(15:30), 0);
    view.advance(open() + 299);
    assert_eq!(view.vwap_by(one, open() + 300), None);
    assert!(view.vwap_by(one, open() + 240).is_some());
    assert_eq!(view.vwap_by(one + 1, open() + 240), None);
}
