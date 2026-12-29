use super::*;
use crate::whatif::judging::{LIKE, WHOLE};
use time::macros::date;

#[test]
fn five_thousand_at_the_open_fall_with_the_time_left_to_two_thousand_and_stay_there() {
    let at = [(375, 5_000), (370, 4_900), (345, 4_600), (300, 4_000)];
    let later = [(225, 3_000), (157, 2_000), (150, 2_000), (15, 2_000)];
    for (left, paths) in at.into_iter().chain(later) {
        assert_eq!(paths_for(LIKE, left), paths, "{left} minutes left");
        assert_eq!(paths_for(WHOLE, left), 2_000, "as many lines as past days");
    }
    assert_eq!(paths_for(LIKE, 400), 5_000);
    assert_eq!(paths_for(LIKE, 0), 2_000);
    let all: Vec<usize> = (0..=375).map(|left| paths_for(LIKE, left)).collect();
    assert!(all.is_sorted());
    assert!(all.iter().all(|paths| paths % 100 == 0));
}

#[test]
fn an_edge_is_read_as_exactly_in_points_all_the_morning() {
    let error = |left: usize| (left as f64 / paths_for(LIKE, left) as f64).sqrt();
    let whole = error(375);
    for left in 160..=375 {
        assert!((error(left) / whole - 1.0).abs() < 0.03, "{left}");
    }
    assert!((15..150).all(|left| error(left) < whole));
}

#[test]
fn a_day_and_an_index_have_their_own_dice() {
    let day = date!(2026 - 12 - 28);
    let of = |index: Index| seed_of_day(index.name(), day);
    let julian = u64::from(day.to_julian_day().unsigned_abs());
    assert_eq!(Index::ALL.map(of), [0, 1, 2, 3].map(|at| julian * 4 + at));
    assert_eq!(
        seed_of_day("NIFTY", day.next_day().unwrap()),
        julian * 4 + 4
    );
}
