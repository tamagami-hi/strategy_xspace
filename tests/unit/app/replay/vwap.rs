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
const MINUTE: u64 = 60;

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

const WORKED: [Row; 6] = [
    (
        0,
        NEAR_LOW,
        (30_000, 2_000),
        (6_000, 800),
        (20_000, 1_000),
        (8_000, 500),
    ),
    (
        1,
        NEAR_LOW,
        (12_000, 2_100),
        (6_100, 900),
        (10_100, 1_100),
        (8_100, 600),
    ),
    (
        30,
        NEAR_LOW,
        (12_200, 2_300),
        (6_000, 1_000),
        (9_900, 1_300),
        (8_200, 700),
    ),
    (
        60,
        NEAR_LOW,
        (12_100, 2_400),
        (6_200, 1_200),
        (10_000, 1_400),
        (7_900, 1_000),
    ),
    (
        61,
        NEAR_HIGH,
        (11_800, 2_600),
        (6_300, 1_300),
        (10_200, 1_500),
        (8_000, 1_100),
    ),
    (
        90,
        NEAR_HIGH,
        (11_600, 2_700),
        (6_500, 1_600),
        (10_400, 1_700),
        (7_800, 1_500),
    ),
];

const LATER: Row = (
    121,
    NEAR_HIGH,
    (11_500, 2_800),
    (6_600, 1_700),
    (10_500, 2_000),
    (7_700, 1_700),
);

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

fn asked(of: VwapOf, width: u64) -> VwapAsked {
    VwapAsked { of, width }
}

fn values_of(day: &DayColumns, asked: VwapAsked) -> Vec<Option<f64>> {
    let answer = vwap_view(day, asked, origin_of(open_ms()));
    let values = answer["value"].as_array().unwrap();
    values.iter().map(Value::as_f64).collect()
}

fn straddle(frames: &[Frame], strike: i64, width: u64) -> Vec<Option<f64>> {
    values_of(&day_of(frames), asked(VwapOf::Straddle { strike }, width))
}

fn added(call: &[Option<f64>], put: &[Option<f64>]) -> Vec<Option<f64>> {
    call.iter()
        .zip(put)
        .map(|(call, put)| Some((*call)? + (*put)?))
        .collect()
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

const HIGH_CALL_60: [Option<f64>; 6] = [
    None,
    Some(10_100.0),
    Some(29_900.0 / 3.0),
    Some(10_000.0),
    Some(10_040.0),
    Some(7_100_000.0 / 700.0),
];

const HIGH_PUT_60: [Option<f64>; 6] = [
    None,
    Some(8_100.0),
    Some(24_500.0 / 3.0),
    Some(8_000.0),
    Some(8_000.0),
    Some((4_000_000.0 + 23_600.0 / 3.0 * 500.0) / 1_000.0),
];

const LOW_CALL_60: [Option<f64>; 6] = [
    None,
    Some(12_000.0),
    Some(36_400.0 / 3.0),
    Some(12_100.0),
    Some(12_000.0),
    Some(8_340_000.0 / 700.0),
];

const LOW_PUT_60: [Option<f64>; 6] = [
    None,
    Some(6_100.0),
    Some(18_100.0 / 3.0),
    Some(18_400.0 / 3.0),
    Some((18_400.0 / 3.0 * 400.0 + 630_000.0) / 500.0),
    Some((18_400.0 / 3.0 * 400.0 + 19_300.0 / 3.0 * 400.0) / 800.0),
];

#[test]
fn a_straddles_vwap_is_its_ce_vwap_plus_its_pe_vwap_with_the_forming_candle_so_far() {
    let day = day_of(&worked());
    let answer = vwap_view(
        &day,
        asked(VwapOf::Straddle { strike: HIGH }, 60),
        open_ms(),
    );
    assert_eq!(answer["from_ts"], json!(open_ms()));
    assert_eq!(answer["after"], json!([0, 1, 30, 60, 61, 90]));
    assert_near(
        &straddle(&worked(), HIGH, 60),
        &added(&HIGH_CALL_60, &HIGH_PUT_60),
        "the straddle at 25,850",
    );
    assert_near(
        &straddle(&worked(), LOW, 60),
        &added(&LOW_CALL_60, &LOW_PUT_60),
        "the straddle at 25,800",
    );
}

#[test]
fn at_width_one_each_second_is_a_candle_and_the_origins_second_only_sets_the_base() {
    let call = [
        None,
        Some(10_100.0),
        Some(2_990_000.0 / 300.0),
        Some(3_990_000.0 / 400.0),
        Some(5_010_000.0 / 500.0),
        Some(7_090_000.0 / 700.0),
    ];
    let put = [
        None,
        Some(8_100.0),
        Some(8_150.0),
        Some(8_000.0),
        Some(8_000.0),
        Some(7_920.0),
    ];
    assert_near(
        &straddle(&worked(), HIGH, 1),
        &added(&call, &put),
        "width 1",
    );
}

#[test]
fn an_unknown_price_counts_its_volume_in_its_candle_and_a_candle_needs_a_known_price() {
    let mut once = worked();
    once[4].quotes[1].call.0 = 0;
    let call = [10_000.0, 7_120_000.0 / 700.0];
    let expected = [
        Some(call[0] + 8_000.0),
        Some(call[1] + HIGH_PUT_60[5].unwrap()),
    ];
    assert_near(
        &straddle(&once, HIGH, 60)[4..],
        &expected,
        "the CE unknown at 09:16:01",
    );
    let mut minute = worked();
    minute[4].quotes[1].call.0 = 0;
    minute[5].quotes[1].call.0 = 0;
    minute.push(frame_of(LATER));
    let put_later = (4_000_000.0 + 23_600.0 / 3.0 * 500.0 + 7_700.0 * 200.0) / 1_200.0;
    let expected = [
        Some(10_000.0 + 8_000.0),
        Some(10_000.0 + HIGH_PUT_60[5].unwrap()),
        Some(7_150_000.0 / 700.0 + put_later),
    ];
    assert_near(
        &straddle(&minute, HIGH, 60)[4..],
        &expected,
        "the CE unknown through 09:16",
    );
}

#[test]
fn a_legs_volume_falling_in_a_candle_makes_the_straddle_unknown_for_the_rest_of_the_day() {
    let mut fell = worked();
    fell[5].quotes[1].call.1 = 1_450;
    fell.push(frame_of(LATER));
    let found = straddle(&fell, HIGH, 60);
    let mut expected = added(&HIGH_CALL_60, &HIGH_PUT_60);
    expected[5] = None;
    expected.push(None);
    assert_near(&found, &expected, "after the CE's volume fell");
    assert_near(
        &straddle(&fell, LOW, 60)[..6],
        &added(&LOW_CALL_60, &LOW_PUT_60),
        "the other strike",
    );
}

#[test]
fn a_leg_without_a_volume_at_or_before_the_origin_is_unknown_all_day() {
    let mut joined = worked();
    joined[0].quotes.truncate(1);
    assert_eq!(straddle(&joined, HIGH, 60), vec![None; 6]);
    assert_near(
        &straddle(&joined, LOW, 60),
        &added(&LOW_CALL_60, &LOW_PUT_60),
        "the strike on the first frame's axis",
    );
    let all = worked();
    assert_eq!(straddle(&all[1..], HIGH, 60), vec![None; 5]);
}

#[test]
fn the_origin_is_the_first_second_floored_to_the_quarter_hour() {
    let quarter = 15 * MINUTE * SECOND;
    assert_eq!(origin_of(open_ms()), open_ms());
    assert_eq!(origin_of(open_ms() + quarter - SECOND), open_ms());
    assert_eq!(origin_of(open_ms() + quarter), open_ms() + quarter);
    assert_eq!(origin_of(open_ms() - SECOND), open_ms() - quarter);
}

#[path = "vwap/atm.rs"]
mod atm;

#[path = "vwap/seconds.rs"]
mod seconds;

fn path_of(asked: Option<Result<VwapAsked, Refused>>) -> Option<Result<VwapAsked, &'static str>> {
    asked.map(|asked| asked.map_err(|(path, _)| path))
}

#[test]
fn a_vwap_asks_for_a_strike_of_the_day_and_one_of_the_charts_widths() {
    let day = day_of(&worked());
    let straddle = VwapOf::Straddle { strike: HIGH };
    assert_eq!(
        path_of(vwap_asked(&day, "straddle_vwap", Some(HIGH), Some(60))),
        Some(Ok(asked(straddle, 60)))
    );
    assert_eq!(
        path_of(vwap_asked(&day, "atm_straddle_vwap", None, Some(900))),
        Some(Ok(asked(VwapOf::AtmStraddle, 900)))
    );
    for (of, strike, width, path) in [
        ("straddle_vwap", None, Some(60), "strike_paise"),
        ("straddle_vwap", Some(1), Some(60), "strike_paise"),
        ("straddle_vwap", Some(HIGH), None, "width_seconds"),
        ("straddle_vwap", Some(HIGH), Some(2), "width_seconds"),
        ("atm_straddle_vwap", None, Some(30), "width_seconds"),
        ("atm_straddle_vwap", None, None, "width_seconds"),
    ] {
        assert_eq!(
            path_of(vwap_asked(&day, of, strike, width)),
            Some(Err(path)),
            "{of} {strike:?} {width:?}"
        );
    }
    assert_eq!(
        path_of(vwap_asked(&day, "straddle", Some(HIGH), Some(60))),
        None
    );
}
