use super::*;
use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use crate::archive::support::named;
use crate::clock::unix_second;
use time::Time;
use time::macros::{date, time};

const STRIKES: [i64; 3] = [2_490_000, 2_500_000, 2_510_000];
const FILL: [Column; 5] = [
    Column::Price(PriceField::Ltp),
    Column::Price(PriceField::Bid),
    Column::Price(PriceField::Ask),
    Column::Quantity(QuantityField::Oi),
    Column::Quantity(QuantityField::Volume),
];

struct Frame {
    at: Time,
    spot: i64,
    ltp: [i64; 3],
    volume: [u64; 3],
    oi: u64,
}

fn second(at: Time) -> u64 {
    unix_second(date!(2026 - 10 - 28), at)
}

fn frames() -> [Frame; 4] {
    [
        Frame {
            at: time!(09:19:00),
            spot: 2_500_100,
            ltp: [9_000, 5_000, 2_000],
            volume: [10, 20, 5],
            oi: 700,
        },
        Frame {
            at: time!(09:19:30),
            spot: 2_500_500,
            ltp: [9_100, 5_000, 2_100],
            volume: [11, 20, 7],
            oi: 800,
        },
        Frame {
            at: time!(09:19:58),
            spot: 0,
            ltp: [0, 5_000, 2_300],
            volume: [12, 20, 9],
            oi: 900,
        },
        Frame {
            at: time!(09:20:02),
            spot: 2_501_000,
            ltp: [9_900, 5_900, 2_900],
            volume: [15, 25, 12],
            oi: 1_000,
        },
    ]
}

fn day(columns: &[Column]) -> View<Arc<DayColumns>> {
    day_of(columns, &frames())
}

fn day_of(columns: &[Column], frames: &[Frame]) -> View<Arc<DayColumns>> {
    let identity = ChainIdentity {
        underlying: named("NIFTY"),
        date: date!(2026 - 10 - 28),
        expiry_date: date!(2026 - 11 - 03),
        axis_untrusted: false,
        duplicates: 0,
        refused_frames: 0,
    };
    let stamps = frames.iter().map(|frame| (second(frame.at) * 1_000, 0));
    let mut assembly = DayAssembly::new(identity, columns, stamps, &[&STRIKES]);
    assembly.allocate();
    let holds = |column| columns.contains(&column);
    for (at, frame) in frames.iter().enumerate() {
        assembly.set_spot(at, Some(frame.spot).filter(|spot| *spot > 0));
        for side in [Side::Call, Side::Put] {
            for position in 0..STRIKES.len() {
                let ltp = Some(frame.ltp[position]).filter(|ltp| *ltp > 0);
                assembly.set_price(at, side, PriceField::Ltp, position, ltp);
                if holds(Column::Quantity(QuantityField::Volume)) {
                    let volume = frame.volume[position];
                    assembly.set_quantity(at, side, QuantityField::Volume, position, volume);
                }
                if holds(Column::Quantity(QuantityField::Oi)) {
                    assembly.set_quantity(at, side, QuantityField::Oi, position, frame.oi);
                }
            }
        }
    }
    let mut view = View::new(Arc::new(assembly.finish()));
    view.advance(second(time!(09:20:02)));
    view
}

fn closes(view: &View<Arc<DayColumns>>) -> Vec<Option<i64>> {
    let snapshot = view.latest().unwrap();
    (0..STRIKES.len())
        .map(|position| snapshot.price(Side::Call, PriceField::Ltp, position))
        .collect()
}

#[test]
fn a_bar_s_close_is_each_strike_s_last_known_price_in_its_window_and_nothing_after_it() {
    let view = day(&FILL);
    let closed = bar_close(&view, second(time!(09:20)), 60).unwrap();
    let snapshot = closed.latest().unwrap();
    assert_eq!(snapshot.second(), second(time!(09:20)));
    assert_eq!(snapshot.timestamp_ms(), second(time!(09:20)) * 1_000);
    assert_eq!(snapshot.strikes(), STRIKES);
    assert_eq!(snapshot.spot(), Some(2_500_500));
    assert_eq!(closes(&closed), [Some(9_100), None, Some(2_300)]);
    assert_eq!(snapshot.price(Side::Put, PriceField::Ltp, 2), Some(2_300));
    assert_eq!(snapshot.price(Side::Call, PriceField::Bid, 2), None);
    assert_eq!(snapshot.price(Side::Call, PriceField::Ask, 2), None);
    assert_eq!(
        snapshot.held_quantity(Side::Call, QuantityField::Oi, 0),
        Some(900)
    );
    assert_eq!(
        snapshot.held_quantity(Side::Call, QuantityField::Volume, 0),
        None
    );
    assert_eq!(
        (
            snapshot.underlying(),
            snapshot.date(),
            snapshot.expiry_date()
        ),
        (named("NIFTY"), date!(2026 - 10 - 28), date!(2026 - 11 - 03))
    );
}

#[test]
fn a_strike_whose_volume_did_not_move_in_the_bar_is_unpriced_and_a_day_without_volume_prices_none()
{
    let traded = bar_close(&day(&FILL), second(time!(09:20)), 60).unwrap();
    assert_eq!(closes(&traded)[1], None);
    let unheld = [FILL[0], FILL[3]];
    let unknown = bar_close(&day(&unheld), second(time!(09:20)), 60).unwrap();
    assert_eq!(closes(&unknown), [None, None, None]);
    assert_eq!(
        unknown
            .latest()
            .unwrap()
            .held_quantity(Side::Call, QuantityField::Oi, 0),
        Some(900)
    );
    let no_oi = bar_close(&day(&[FILL[0]]), second(time!(09:20)), 60).unwrap();
    let snapshot = no_oi.latest().unwrap();
    assert_eq!(
        snapshot.held_quantity(Side::Call, QuantityField::Oi, 0),
        None
    );
    assert_eq!(closes(&no_oi), [None, None, None]);
}

fn late_start() -> [Frame; 4] {
    [
        Frame {
            at: time!(09:19:40),
            spot: 2_500_100,
            ltp: [4_000, 3_000, 2_000],
            volume: [30, 30, 30],
            oi: 700,
        },
        Frame {
            at: time!(09:19:50),
            spot: 2_500_200,
            ltp: [4_000, 3_100, 2_000],
            volume: [30, 31, 30],
            oi: 800,
        },
        Frame {
            at: time!(09:20:00),
            spot: 2_500_300,
            ltp: [4_000, 3_100, 0],
            volume: [30, 31, 32],
            oi: 900,
        },
        Frame {
            at: time!(09:20:02),
            spot: 2_500_400,
            ltp: [4_500, 3_500, 2_500],
            volume: [35, 35, 35],
            oi: 1_000,
        },
    ]
}

#[test]
fn a_capture_that_starts_inside_the_bar_prices_only_a_trade_seen_after_its_first_frame() {
    let view = day_of(&FILL, &late_start());
    let closed = bar_close(&view, second(time!(09:20)), 60).unwrap();
    assert_eq!(closes(&closed), [None, Some(3_100), None]);
    assert_eq!(closed.latest().unwrap().spot(), Some(2_500_300));
}

#[test]
fn after_a_capture_gap_a_rise_since_a_frame_before_the_bar_s_start_is_no_trade_in_the_bar() {
    let gapped = [
        Frame {
            at: time!(09:17),
            spot: 2_500_000,
            ltp: [3_900, 2_900, 1_900],
            volume: [10, 10, 10],
            oi: 700,
        },
        Frame {
            at: time!(09:19:40),
            spot: 2_500_100,
            ltp: [4_000, 3_000, 2_000],
            volume: [15, 15, 15],
            oi: 800,
        },
        Frame {
            at: time!(09:20:00),
            spot: 2_500_300,
            ltp: [4_000, 3_100, 2_000],
            volume: [15, 16, 15],
            oi: 900,
        },
    ];
    let view = day_of(&FILL, &gapped);
    let closed = bar_close(&view, second(time!(09:20)), 60).unwrap();
    assert_eq!(closes(&closed), [None, Some(3_100), None]);
    let started = bar_close(&view, second(time!(09:17)), 60).unwrap();
    assert_eq!(closes(&started), [None, None, None]);
}

#[test]
fn a_bar_with_no_captured_frame_has_no_close() {
    let view = day(&FILL);
    assert!(bar_close(&view, second(time!(09:18)), 60).is_none());
    assert!(bar_close(&view, second(time!(09:20:01)), 1).is_none());
}
