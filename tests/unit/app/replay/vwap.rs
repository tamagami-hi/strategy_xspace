use super::*;
use ssp_core::archive::chain::assembly::{ChainIdentity, DayAssembly};
use ssp_core::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use ssp_core::archive::layout::Underlying;
use time::OffsetDateTime;
use time::macros::{date, datetime};

const OPEN: OffsetDateTime = datetime!(2026-11-27 09:15:00 +05:30);
const LOW: i64 = 2_580_000;
const HIGH: i64 = 2_585_000;
const NEAR_LOW: i64 = 2_580_500;
const NEAR_HIGH: i64 = 2_584_900;
const SECOND: u64 = 1_000;
const WITHIN_A_SECOND: u64 = 500;

#[derive(Debug, Clone, Copy)]
struct Quote {
    strike: i64,
    call: (i64, u64),
    put: (i64, u64),
}

#[derive(Debug, Clone)]
struct Frame {
    at: u64,
    within: u64,
    spot: i64,
    quotes: Vec<Quote>,
}

type Row = (u64, i64, (i64, u64), (i64, u64), (i64, u64), (i64, u64));

const WORKED: [Row; 7] = [
    (
        0,
        NEAR_LOW,
        (12_000, 2_000),
        (6_000, 1_000),
        (10_000, 1_000),
        (8_000, 500),
    ),
    (
        59,
        NEAR_LOW,
        (12_100, 2_100),
        (6_100, 1_100),
        (10_100, 1_100),
        (8_100, 600),
    ),
    (
        60,
        NEAR_LOW,
        (12_200, 2_300),
        (6_200, 1_150),
        (10_200, 1_200),
        (8_200, 650),
    ),
    (
        119,
        NEAR_HIGH,
        (12_300, 2_400),
        (6_300, 1_300),
        (10_300, 1_400),
        (8_300, 700),
    ),
    (
        150,
        NEAR_HIGH,
        (12_400, 2_600),
        (6_400, 1_350),
        (10_400, 1_500),
        (8_400, 900),
    ),
    (
        179,
        NEAR_LOW,
        (12_500, 2_700),
        (6_500, 1_500),
        (10_500, 1_700),
        (8_500, 1_000),
    ),
    (
        181,
        NEAR_LOW,
        (12_600, 2_800),
        (6_600, 1_600),
        (10_600, 1_800),
        (8_600, 1_100),
    ),
];

const THIRD_MINUTE: f64 = (18_600.0 * 100.0 + 19_000.0 * 200.0) / 300.0;

const HIGH_VWAP: [Option<f64>; 7] = [
    None,
    None,
    None,
    None,
    Some(18_600.0),
    Some(18_600.0),
    Some((18_600.0 * 100.0 + 19_000.0 * 300.0) / 400.0),
];

const LOW_VWAP: [Option<f64>; 7] = [
    None,
    None,
    None,
    None,
    Some(18_600.0),
    Some(18_600.0),
    Some((18_600.0 * 200.0 + 19_000.0 * 200.0) / 400.0),
];

const ATM_VWAP: [Option<f64>; 7] = [
    None,
    None,
    None,
    None,
    Some(18_600.0),
    Some(18_600.0),
    Some(THIRD_MINUTE),
];

fn frame_of((at, spot, low_call, low_put, high_call, high_put): Row) -> Frame {
    let low = Quote {
        strike: LOW,
        call: low_call,
        put: low_put,
    };
    let high = Quote {
        strike: HIGH,
        call: high_call,
        put: high_put,
    };
    Frame {
        at,
        spot,
        within: WITHIN_A_SECOND,
        quotes: vec![low, high],
    }
}

fn worked() -> Vec<Frame> {
    WORKED.into_iter().map(frame_of).collect()
}

fn open_ms() -> u64 {
    OPEN.unix_timestamp() as u64 * SECOND
}

fn day_of(frames: &[Frame]) -> DayColumns {
    let identity = ChainIdentity {
        underlying: Underlying::from_name("NIFTY").unwrap(),
        date: date!(2026 - 11 - 27),
        expiry_date: date!(2026 - 12 - 01),
        axis_untrusted: false,
        duplicates: 0,
        refused_frames: 0,
    };
    let axes: Vec<Vec<i64>> = frames
        .iter()
        .map(|frame| frame.quotes.iter().map(|quote| quote.strike).collect())
        .collect();
    let axes: Vec<&[i64]> = axes.iter().map(Vec::as_slice).collect();
    let rows = frames
        .iter()
        .enumerate()
        .map(|(axis, frame)| (open_ms() + frame.at * SECOND + frame.within, axis as u32));
    let columns = [
        Column::Price(PriceField::Ltp),
        Column::Quantity(QuantityField::Volume),
    ];
    let mut assembly = DayAssembly::new(identity, &columns, rows, &axes);
    assembly.allocate();
    for (at, frame) in frames.iter().enumerate() {
        assembly.set_spot(at, Some(frame.spot));
        for (position, quote) in frame.quotes.iter().enumerate() {
            for (side, (ltp, volume)) in [(Side::Call, quote.call), (Side::Put, quote.put)] {
                assembly.set_price(at, side, PriceField::Ltp, position, Some(ltp));
                assembly.set_quantity(at, side, QuantityField::Volume, position, volume);
            }
        }
    }
    assembly.finish()
}

fn values_of(day: &DayColumns, asked: VwapAsked) -> Vec<Option<f64>> {
    let answer = vwap_view(day, asked);
    let values = answer["value"].as_array().unwrap();
    values.iter().map(Value::as_f64).collect()
}

fn straddle(frames: &[Frame], strike: i64) -> Vec<Option<f64>> {
    values_of(&day_of(frames), VwapAsked::Straddle { strike })
}

fn atm(frames: &[Frame]) -> Vec<Option<f64>> {
    values_of(&day_of(frames), VwapAsked::AtmStraddle)
}

fn assert_near(found: &[Option<f64>], expected: &[Option<f64>], what: &str) {
    assert_eq!(found.len(), expected.len(), "{what}: {found:?}");
    for (at, (found, expected)) in found.iter().zip(expected).enumerate() {
        match (found, expected) {
            (Some(found), Some(expected)) => assert!(
                (found - expected).abs() < 1e-6,
                "{what} at frame {at}: {found} against {expected}"
            ),
            _ => assert_eq!(found, expected, "{what} at frame {at}"),
        }
    }
}

#[test]
fn a_straddles_vwap_weighs_each_minutes_last_price_by_its_smaller_legs_volume() {
    let day = day_of(&worked());
    let answer = vwap_view(&day, VwapAsked::Straddle { strike: HIGH });
    assert_eq!(answer["from_ts"], json!(open_ms()));
    assert_eq!(answer["after"], json!([0, 59, 60, 119, 150, 179, 181]));
    assert_near(
        &straddle(&worked(), HIGH),
        &HIGH_VWAP,
        "the straddle at 25,850",
    );
    assert_near(
        &straddle(&worked(), LOW),
        &LOW_VWAP,
        "the straddle at 25,800",
    );
}

#[test]
fn the_atm_straddle_carries_one_total_across_its_strike_changes() {
    assert_near(&atm(&worked()), &ATM_VWAP, "the ATM straddle");
    let mut dark = worked();
    dark[3].spot = 0;
    let earlier = (18_400.0 * 200.0 + 19_000.0 * 200.0) / 400.0;
    let expected = [
        None,
        None,
        None,
        None,
        Some(18_400.0),
        Some(18_400.0),
        Some(earlier),
    ];
    assert_near(&atm(&dark), &expected, "no spot at 09:16:59");
}

#[test]
fn a_strike_off_a_frames_axis_keeps_its_last_reading_and_priced_second() {
    let mut off = worked();
    off[3].quotes.truncate(1);
    let second = (18_400.0 * 50.0 + 19_000.0 * 350.0) / 400.0;
    let expected = [
        None,
        None,
        None,
        None,
        Some(18_400.0),
        Some(18_400.0),
        Some(second),
    ];
    assert_near(
        &straddle(&off, HIGH),
        &expected,
        "25,850 off the axis at 09:16:59",
    );
}

#[test]
fn an_unknown_price_leaves_the_minute_its_last_priced_second() {
    let mut once = worked();
    once[3].quotes[1].call.0 = 0;
    let expected = [
        None,
        None,
        None,
        None,
        Some(18_400.0),
        Some(18_400.0),
        Some((18_400.0 * 100.0 + 19_000.0 * 300.0) / 400.0),
    ];
    assert_near(
        &straddle(&once, HIGH),
        &expected,
        "the CE unknown at 09:16:59",
    );
}

#[test]
fn a_fallen_volume_weighs_nothing_and_is_the_next_baseline() {
    let mut fell = worked();
    fell[5].quotes[1].call.1 = 1_300;
    fell.push(frame_of((
        241,
        NEAR_LOW,
        (0, 0),
        (0, 0),
        (10_700, 1_900),
        (8_700, 1_200),
    )));
    fell[7].quotes[0] = fell[6].quotes[0];
    let after = (18_600.0 * 100.0 + 19_200.0 * 100.0) / 200.0;
    let expected = [
        None,
        None,
        None,
        None,
        Some(18_600.0),
        Some(18_600.0),
        Some(18_600.0),
        Some(after),
    ];
    assert_near(
        &straddle(&fell, HIGH),
        &expected,
        "after the CE's volume fell",
    );
}

#[test]
fn two_frames_in_one_second_read_as_the_later() {
    let mut twice = worked();
    let mut early = twice[3].clone();
    early.within = 100;
    early.quotes[1].call = (99_900, 9_999);
    twice.insert(3, early);
    let mut expected = HIGH_VWAP.to_vec();
    expected.insert(3, None);
    assert_near(
        &straddle(&twice, HIGH),
        &expected,
        "an earlier frame at 09:16:59",
    );
}

#[path = "vwap/ahead.rs"]
mod ahead;

fn path_of(asked: Option<Result<VwapAsked, Refused>>) -> Option<Result<VwapAsked, &'static str>> {
    asked.map(|asked| asked.map_err(|(path, _)| path))
}

#[test]
fn a_straddle_vwap_asks_for_a_strike_of_the_day_and_the_atm_one_for_none() {
    let day = day_of(&worked());
    assert_eq!(
        path_of(vwap_asked(&day, "straddle_vwap", Some(HIGH))),
        Some(Ok(VwapAsked::Straddle { strike: HIGH }))
    );
    assert_eq!(
        path_of(vwap_asked(&day, "atm_straddle_vwap", Some(1))),
        Some(Ok(VwapAsked::AtmStraddle))
    );
    for strike in [None, Some(1)] {
        assert_eq!(
            path_of(vwap_asked(&day, "straddle_vwap", strike)),
            Some(Err("strike_paise")),
            "{strike:?}"
        );
    }
    assert_eq!(path_of(vwap_asked(&day, "straddle", Some(HIGH))), None);
}
