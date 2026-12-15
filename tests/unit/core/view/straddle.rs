use super::{StraddlePick, cheapest_straddle, straddle_at, straddle_by};
use crate::archive::support::{ltp_day, ltp_frame};
use crate::registry::table::Registry;
use crate::view::View;
use std::sync::Arc;

const FIRST_MS: u64 = 1_793_164_500_000;

#[test]
fn a_straddle_is_both_legs_at_one_strike_and_unknown_with_either_missing() {
    let rows = [(2_490_000, 12_000, 0), (2_500_000, 9_000, 9_500)];
    let (_root, day) = ltp_day(&[ltp_frame(FIRST_MS, 2_500_100, &rows)]);
    assert_eq!(straddle_at(&day, 0, 1), Some(18_500));
    assert_eq!(straddle_at(&day, 0, 0), None);
}

#[test]
fn the_cheapest_straddle_counts_only_strikes_with_both_legs_priced() {
    let rows = [
        (2_480_000, 3_000, 0),
        (2_490_000, 10_000, 9_000),
        (2_500_000, 9_000, 9_500),
        (2_510_000, 0, 2_000),
    ];
    let (_root, day) = ltp_day(&[ltp_frame(FIRST_MS, 2_500_100, &rows)]);
    assert_eq!(cheapest_straddle(&day, 0), Some((2, 18_500)));
}

#[test]
fn a_tie_takes_the_lower_strike() {
    let rows = [
        (2_490_000, 11_000, 8_000),
        (2_500_000, 9_000, 10_000),
        (2_510_000, 8_000, 11_000),
    ];
    let (_root, day) = ltp_day(&[ltp_frame(FIRST_MS, 2_500_100, &rows)]);
    assert_eq!(cheapest_straddle(&day, 0), Some((0, 19_000)));
}

#[test]
fn the_cheapest_straddle_reads_each_frame_s_own_axis_and_is_unknown_without_a_pair() {
    let first = [(2_490_000, 10_000, 9_000), (2_500_000, 9_000, 9_500)];
    let second = [
        (2_500_000, 9_000, 9_500),
        (2_510_000, 8_000, 9_000),
        (2_520_000, 7_000, 0),
    ];
    let none = [(2_500_000, 9_000, 0)];
    let (_root, day) = ltp_day(&[
        ltp_frame(FIRST_MS, 2_500_100, &first),
        ltp_frame(FIRST_MS + 1_000, 2_510_100, &second),
        ltp_frame(FIRST_MS + 2_000, 2_510_100, &none),
    ]);
    assert_eq!(cheapest_straddle(&day, 0), Some((1, 18_500)));
    assert_eq!(cheapest_straddle(&day, 1), Some((1, 17_000)));
    assert_eq!(cheapest_straddle(&day, 2), None);
    let ids = Registry::default();
    let mut view = View::new(Arc::clone(&day), &ids);
    view.advance(FIRST_MS / 1000 + 1);
    let snapshot = view.latest().unwrap();
    assert_eq!(snapshot.cheapest_straddle(), Some((1, 17_000)));
    assert_eq!(snapshot.straddle(0), Some(18_500));
}

const OPEN: u64 = 1_793_159_100;
const LOW: i64 = 2_495_000;
const MID: i64 = 2_500_000;
const HIGH: i64 = 2_505_000;

type Rows = [(i64, i64, i64); 3];

fn rows(low: (i64, i64), mid: (i64, i64), high: (i64, i64)) -> Rows {
    [
        (LOW, low.0, low.1),
        (MID, mid.0, mid.1),
        (HIGH, high.0, high.1),
    ]
}

fn flipping_day() -> (
    tempfile::TempDir,
    Arc<crate::archive::chain::day::DayColumns>,
) {
    let frame = |after: u64, spot: i64, rows: Rows| ltp_frame((OPEN + after) * 1_000, spot, &rows);
    ltp_day(&[
        frame(
            0,
            2_500_400,
            rows((9_000, 6_000), (7_000, 7_600), (5_000, 9_900)),
        ),
        frame(
            20,
            2_500_400,
            rows((9_100, 6_000), (7_100, 7_600), (5_100, 9_900)),
        ),
        frame(
            59,
            2_503_000,
            rows((9_500, 5_800), (7_400, 7_300), (5_300, 9_600)),
        ),
        frame(
            60,
            2_503_000,
            rows((9_600, 5_700), (7_500, 7_200), (5_500, 9_500)),
        ),
        frame(
            90,
            2_501_000,
            rows((9_400, 5_900), (7_300, 7_400), (5_200, 9_700)),
        ),
        frame(
            120,
            2_501_000,
            rows((9_300, 6_000), (7_200, 7_600), (0, 9_800)),
        ),
    ])
}

#[test]
fn a_straddle_picked_by_reference_reads_each_frame_s_own_atm_and_axis() {
    let (_root, day) = flipping_day();
    let read = |pick: StraddlePick| {
        (0..day.len())
            .map(|f| straddle_by(&day, f, pick))
            .collect::<Vec<_>>()
    };
    let atm = [14_600, 14_700, 14_900, 15_000, 14_700, 14_800].map(Some);
    assert_eq!(read(StraddlePick::Atm(0)), atm);
    let above = [Some(14_900), Some(15_000), None, None, Some(14_900), None];
    assert_eq!(read(StraddlePick::Atm(1)), above);
    let below = [
        Some(15_000),
        Some(15_100),
        Some(14_700),
        Some(14_700),
        Some(15_300),
        Some(15_300),
    ];
    assert_eq!(read(StraddlePick::Atm(-1)), below);
    let far = [None, None, Some(15_300), Some(15_300), None, None];
    assert_eq!(read(StraddlePick::Atm(-2)), far);
    let mid = [14_600, 14_700, 14_700, 14_700, 14_700, 14_800].map(Some);
    assert_eq!(read(StraddlePick::Strike(MID)), mid);
    assert_eq!(read(StraddlePick::Strike(2_510_000)), [None; 6]);
    let cheapest = [14_600, 14_700, 14_700, 14_700, 14_700, 14_800].map(Some);
    assert_eq!(read(StraddlePick::Cheapest), cheapest);
    let ids = Registry::default();
    let mut view = View::new(Arc::clone(&day), &ids);
    view.advance(OPEN + 75);
    let snapshot = view.latest().unwrap();
    assert_eq!(snapshot.straddle_by(StraddlePick::Atm(0)), Some(15_000));
    assert_eq!(snapshot.straddle_by(StraddlePick::Atm(-1)), Some(14_700));
}

#[test]
fn a_straddle_s_bars_are_derived_from_its_one_series_while_its_strike_moves() {
    use crate::view::bars::Timeframe;
    use crate::view::series::PriceSeries;
    use std::num::NonZeroU16;
    let (_root, day) = flipping_day();
    let ids = Registry::default();
    let mut view = View::new(Arc::clone(&day), &ids);
    let minute = Timeframe::Minutes(NonZeroU16::MIN);
    let close = time::macros::time!(15:30);
    let atm = view.track_bars(
        PriceSeries::Straddle(StraddlePick::Atm(0)),
        minute,
        close,
        0,
    );
    let above = view.track_bars(
        PriceSeries::Straddle(StraddlePick::Atm(1)),
        minute,
        close,
        0,
    );
    view.advance(OPEN + 120);
    let shape = |track: usize| {
        let bars = view.bars(track).unwrap();
        bars.iter()
            .map(|b| {
                (
                    b.end - OPEN,
                    b.open,
                    b.high,
                    b.low,
                    b.close,
                    b.volume,
                    b.gapped,
                )
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(
        shape(atm),
        [
            (60, 14_700, 15_000, 14_700, 15_000, None, 57),
            (120, 14_700, 14_800, 14_700, 14_800, None, 58),
        ]
    );
    assert_eq!(
        shape(above),
        [
            (60, 15_000, 15_000, 15_000, 15_000, None, 59),
            (120, 14_900, 14_900, 14_900, 14_900, None, 59),
        ]
    );
}

#[test]
fn a_straddle_is_unknown_while_either_leg_has_not_traded_today() {
    use crate::archive::support::{Cell, cell_frame};
    let leg = |ltp, volume| Cell {
        ltp,
        oi: 1_000,
        volume,
        bid: ltp - 10,
        ask: ltp + 10,
    };
    let (_root, day) = ltp_day(&[
        cell_frame(
            FIRST_MS,
            2_500_100,
            &[(2_500_000, leg(9_000, 0), leg(9_500, 40))],
        ),
        cell_frame(
            FIRST_MS + 1_000,
            2_500_100,
            &[(2_500_000, leg(9_100, 5), leg(9_400, 41))],
        ),
    ]);
    assert_eq!(straddle_at(&day, 0, 0), None);
    assert_eq!(straddle_at(&day, 1, 0), Some(18_500));
    assert_eq!(cheapest_straddle(&day, 0), None);
}
