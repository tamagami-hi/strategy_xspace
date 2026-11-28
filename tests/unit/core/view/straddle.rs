use super::{cheapest_straddle, straddle_at};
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
