use super::*;
use time::macros::date;

const DATES: [Date; 4] = [
    date!(2021 - 01 - 01),
    date!(2020 - 12 - 31),
    date!(2021 - 01 - 04),
    date!(2021 - 12 - 31),
];

#[test]
fn days_of_one_week_stay_together_across_a_new_year() {
    let weeks = ByWeek::of(DATES);
    assert_eq!(weeks.weeks, 3);
    assert_eq!(weeks.sums(&[1.0, 2.0, 4.0, 8.0]), [3.0, 4.0, 8.0]);
    let found = weeks.redrawn([&[1.0, 2.0, 4.0, 8.0], &[1.0; 4]]);
    assert_eq!(found.len(), REDRAWS);
    assert!(found.iter().all(|[sum, _]| (9.0..=24.0).contains(sum)));
    assert!(found.contains(&[9.0, 6.0]), "three times the first week");
}

#[test]
fn the_share_above_nothing_is_one_for_gains_alone_and_a_half_where_nothing_is_gained() {
    let dates = (0..294_i64).map(|day| DATES[2] + time::Duration::days(day));
    let weeks = ByWeek::of(dates);
    assert_eq!(weeks.share_above_nothing(&[0.5; 294]), Some(1.0));
    assert_eq!(weeks.share_above_nothing(&[0.0; 294]), Some(0.0));
    let even: Vec<f64> = (0..294).map(|day| [1.0, -1.0][day / 7 % 2]).collect();
    let share = weeks.share_above_nothing(&even).unwrap();
    assert!((0.3..0.7).contains(&share), "{share}");
    assert_eq!(ByWeek::of([]).share_above_nothing(&[]), None);
}

#[test]
fn the_middle_98_of_a_hundred_leaves_one_out_a_side() {
    let values = (0..100).rev().map(f64::from).collect();
    assert_eq!(middle_98(values), Some([1.0, 98.0]));
    assert_eq!(middle_98(vec![3.0]), Some([3.0, 3.0]));
    assert_eq!(middle_98(vec![]), None);
}
