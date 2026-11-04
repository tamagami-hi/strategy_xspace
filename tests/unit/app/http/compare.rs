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
