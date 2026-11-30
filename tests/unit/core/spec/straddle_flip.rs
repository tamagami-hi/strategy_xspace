use super::tests::read_at;
use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::expr::Value;
use crate::view::straddle_vwap::{StraddleOf, straddle_vwap_line};
use std::sync::Arc;
use time::macros::{date, datetime};

const LOW: i64 = 2_580_000;
const HIGH: i64 = 2_585_000;
const NEAR_LOW: i64 = 2_580_500;
const NEAR_HIGH: i64 = 2_584_900;

type Quote = (i64, u64);
type Row = (u64, i64, [Quote; 4]);

const WORKED: [Row; 7] = [
    (
        0,
        NEAR_LOW,
        [
            (12_000, 2_000),
            (6_000, 1_000),
            (10_000, 1_000),
            (8_000, 500),
        ],
    ),
    (
        59,
        NEAR_LOW,
        [
            (12_100, 2_100),
            (6_100, 1_100),
            (10_100, 1_100),
            (8_100, 600),
        ],
    ),
    (
        60,
        NEAR_LOW,
        [
            (12_200, 2_300),
            (6_200, 1_150),
            (10_200, 1_200),
            (8_200, 650),
        ],
    ),
    (
        119,
        NEAR_HIGH,
        [
            (12_300, 2_400),
            (6_300, 1_300),
            (10_300, 1_400),
            (8_300, 700),
        ],
    ),
    (
        150,
        NEAR_HIGH,
        [
            (12_400, 2_600),
            (6_400, 1_350),
            (10_400, 1_500),
            (8_400, 900),
        ],
    ),
    (
        179,
        NEAR_LOW,
        [
            (12_500, 2_700),
            (6_500, 1_500),
            (10_500, 1_700),
            (8_500, 1_000),
        ],
    ),
    (
        181,
        NEAR_LOW,
        [
            (12_600, 2_800),
            (6_600, 1_600),
            (10_600, 1_800),
            (8_600, 1_100),
        ],
    ),
];

const THIRD_MINUTE: f64 = (18_600.0 * 100.0 + 19_000.0 * 200.0) / 300.0;

fn open() -> u64 {
    datetime!(2026-11-27 09:15:00 +05:30).unix_timestamp() as u64
}

fn worked_day() -> Arc<DayColumns> {
    let identity = ChainIdentity {
        underlying: Underlying::from_name("NIFTY").unwrap(),
        date: date!(2026 - 11 - 27),
        expiry_date: date!(2026 - 12 - 01),
        axis_untrusted: false,
        duplicates: 0,
        refused_frames: 0,
    };
    let axis = [LOW, HIGH];
    let axes = vec![&axis[..]; WORKED.len()];
    let rows = WORKED
        .iter()
        .enumerate()
        .map(|(frame, row)| ((open() + row.0) * 1_000 + 500, frame as u32));
    let columns = [
        Column::Price(PriceField::Ltp),
        Column::Quantity(QuantityField::Volume),
    ];
    let mut assembly = DayAssembly::new(identity, &columns, rows, &axes);
    assembly.allocate();
    for (frame, (_, spot, quotes)) in WORKED.iter().enumerate() {
        assembly.set_spot(frame, Some(*spot));
        let cells = [
            (0, Side::Call, quotes[0]),
            (0, Side::Put, quotes[1]),
            (1, Side::Call, quotes[2]),
            (1, Side::Put, quotes[3]),
        ];
        for (position, side, (ltp, volume)) in cells {
            assembly.set_price(frame, side, PriceField::Ltp, position, Some(ltp));
            assembly.set_quantity(frame, side, QuantityField::Volume, position, volume);
        }
    }
    Arc::new(assembly.finish())
}

#[test]
fn the_atm_straddle_vwap_follows_a_strike_flip_inside_a_minute_as_the_replay_does() {
    let day = worked_day();
    let frames: Vec<u64> = WORKED.iter().map(|row| open() + row.0).collect();
    let read = read_at(&day, r#"straddle_vwap("atm")"#, &frames);
    let replay: Vec<Value> = straddle_vwap_line(&day, StraddleOf::Atm)
        .into_iter()
        .map(|vwap| vwap.map_or(Value::Unknown, Value::Number))
        .collect();
    assert_eq!(read, replay);
    let worked = [
        None,
        None,
        None,
        None,
        Some(18_600.0),
        Some(18_600.0),
        Some(THIRD_MINUTE),
    ];
    let near = |found: &Value, wanted: &Option<f64>| match (found.number(), wanted) {
        (Some(found), Some(wanted)) => (found - wanted).abs() < 1e-9,
        (found, wanted) => found == *wanted,
    };
    assert!(
        read.iter()
            .zip(&worked)
            .all(|(found, wanted)| near(found, wanted)),
        "{read:?}"
    );
    let ended = [open() + 119, open() + 120, open() + 180];
    let at_ends = read_at(&day, r#"straddle_vwap("atm")"#, &ended);
    assert_eq!(at_ends[0], Value::Unknown);
    assert_eq!(at_ends[1], Value::Number(18_600.0));
    assert!(near(&at_ends[2], &Some(THIRD_MINUTE)), "{at_ends:?}");
}
