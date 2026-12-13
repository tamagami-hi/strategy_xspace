use super::*;

#[test]
fn two_series_moving_together_correlate_at_one_and_apart_at_minus_one() {
    let together = [(1.0, 2.0), (2.0, 4.0), (3.0, 6.0)];
    assert!((pearson(&together).unwrap() - 1.0).abs() < 1e-12);
    let apart = [(1.0, 3.0), (2.0, 2.0), (3.0, 1.0)];
    assert!((pearson(&apart).unwrap() + 1.0).abs() < 1e-12);
}

#[test]
fn a_flat_series_or_too_few_days_has_no_correlation() {
    assert_eq!(pearson(&[(1.0, 2.0), (1.0, 3.0)]), None);
    assert_eq!(pearson(&[(1.0, 2.0)]), None);
    assert_eq!(pearson(&[]), None);
}

#[test]
fn each_run_names_the_days_only_it_has_data_for() {
    use time::macros::date;
    let ids = [Uuid::from_u128(1), Uuid::from_u128(2), Uuid::from_u128(3)];
    let (july, both, october) = (
        date!(2026 - 07 - 27),
        date!(2026 - 10 - 19),
        date!(2026 - 10 - 20),
    );
    let held = [
        BTreeSet::from([july, both]),
        BTreeSet::from([both, october]),
        BTreeSet::from([both]),
    ];
    let named = only_in(&ids, &held);
    let days = |at: usize| named[&ids[at].to_string()].clone();
    assert_eq!(days(0), ["2026-07-27"]);
    assert_eq!(days(1), ["2026-10-20"]);
    assert!(days(2).is_empty());
}
