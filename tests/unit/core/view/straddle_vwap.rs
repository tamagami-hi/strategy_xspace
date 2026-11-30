use super::*;
use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side, WIRE_ORDER};
use crate::archive::support::{fixtures, named};
use crate::view::vwap::stamp_by;
use time::macros::date;

const STRIKE: i64 = 2_500_000;
const ATM_LINE: [Option<f64>; 19] = [
    None,
    None,
    Some(20_000.0),
    Some(19_975.0),
    Some(19_950.0),
    Some(19_937.5),
    Some(19_930.0),
    Some(119_650.0 / 6.0),
    Some(119_650.0 / 6.0),
    Some(20_411.0),
    Some(15_987_700.0 / 780.0),
    Some(15_987_700.0 / 780.0),
    Some(19_730_900.0 / 940.0),
    Some(19_730_900.0 / 940.0),
    Some(24_430_900.0 / 1_140.0),
    Some(24_430_900.0 / 1_140.0),
    Some(28_450_900.0 / 1_340.0),
    Some(28_450_900.0 / 1_340.0),
    Some(31_654_900.0 / 1_520.0),
];

fn put_day() -> DayColumns {
    let root = fixtures().join("examples/sides");
    DayColumns::open(&root, named("NIFTY"), date!(2026 - 11 - 04), &WIRE_ORDER).unwrap()
}

fn assert_near(found: &[Option<f64>], expected: &[Option<f64>]) {
    assert_eq!(found.len(), expected.len(), "{found:?}");
    for (frame, (found, expected)) in found.iter().zip(expected).enumerate() {
        match (found, expected) {
            (Some(found), Some(expected)) => assert!(
                (found - expected).abs() < 1e-6,
                "frame {frame}: {found} against {expected}"
            ),
            _ => assert_eq!(found, expected, "frame {frame}"),
        }
    }
}

fn cut(day: &DayColumns, frames: usize) -> DayColumns {
    let identity = ChainIdentity {
        underlying: day.underlying(),
        date: day.date(),
        expiry_date: day.expiry_date(),
        axis_untrusted: false,
        duplicates: 0,
        refused_frames: 0,
    };
    let axes: Vec<&[i64]> = (0..frames).map(|frame| day.strikes(frame)).collect();
    let rows = (0..frames).map(|frame| (day.timestamp_ms(frame), frame as u32));
    let columns = [
        Column::Price(PriceField::Ltp),
        Column::Quantity(QuantityField::Volume),
    ];
    let mut assembly = DayAssembly::new(identity, &columns, rows, &axes);
    assembly.allocate();
    for frame in 0..frames {
        assembly.set_spot(frame, day.spot(frame));
        for position in 0..day.width(frame) {
            for side in [Side::Call, Side::Put] {
                let ltp = day.price(frame, side, PriceField::Ltp, position);
                let volume = day.quantity(frame, side, QuantityField::Volume, position);
                assembly.set_price(frame, side, PriceField::Ltp, position, ltp);
                assembly.set_quantity(frame, side, QuantityField::Volume, position, volume);
            }
        }
    }
    assembly.finish()
}

#[test]
fn the_atm_straddle_s_vwap_weighs_each_minute_by_its_smaller_leg_s_traded_volume() {
    let day = put_day();
    assert_near(&straddle_vwap_line(&day, StraddleOf::Atm), &ATM_LINE);
}

#[test]
fn one_strike_s_vwap_weighs_that_strike_alone() {
    let day = put_day();
    let line = straddle_vwap_line(&day, StraddleOf::Strike(STRIKE));
    assert_near(&line[..10], &[&ATM_LINE[..9], &[Some(20_455.0)]].concat());
    let off = straddle_vwap_line(&day, StraddleOf::Strike(STRIKE + 1));
    assert!(off.iter().all(Option::is_none), "{off:?}");
}

#[test]
fn a_minute_is_read_once_it_has_ended_and_never_before() {
    let day = put_day();
    let stamps = straddle_stamps(&day, StraddleOf::Atm);
    let at = |hour, minute, second| {
        let time = time::Time::from_hms(hour, minute, second).unwrap();
        stamp_by(&stamps, crate::clock::unix_second(day.date(), time))
    };
    assert_eq!(at(9, 50, 59), Some(119_650.0 / 6.0));
    assert_eq!(at(9, 51, 0), Some(20_411.0));
    assert_eq!(at(9, 20, 59), None);
}

#[test]
fn every_value_is_the_one_the_day_cut_after_its_frame_gives() {
    let day = put_day();
    for of in [StraddleOf::Atm, StraddleOf::Strike(STRIKE)] {
        let whole = straddle_vwap_line(&day, of);
        for frames in 1..=day.len() {
            let cut = straddle_vwap_line(&cut(&day, frames), of);
            assert_eq!(cut, whole[..frames], "{of:?} cut after {frames} frames");
        }
    }
}
