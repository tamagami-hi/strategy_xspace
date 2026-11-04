use super::super::fixture::assert_near;
use super::*;

#[test]
fn a_mean_and_a_sample_deviation_worked_by_hand() {
    assert_near(mean(&[1.0, 2.0, 3.0, 4.0]), 2.5, 1e-15);
    let values = [2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
    assert_near(sample_sd(&values), (32.0f64 / 7.0).sqrt(), 1e-14);
}

#[test]
fn skew_and_kurtosis_worked_by_hand() {
    let values = [1.0, 2.0, 3.0, 10.0];
    assert_near(skew(&values), 45.0 / 12.5f64.powf(1.5), 1e-14);
    assert_near(kurtosis(&values), 348.5 / 156.25, 1e-14);
    assert_near(excess_kurtosis(&values), 348.5 / 156.25 - 3.0, 1e-14);
}

#[test]
fn a_sample_too_small_is_unknown_not_zero() {
    assert_eq!(mean(&[]), None);
    assert_eq!(sample_sd(&[1.0]), None);
    assert_eq!(skew(&[1.0, 2.0]), None);
    assert_eq!(kurtosis(&[1.0, 2.0, 3.0]), None);
    assert_eq!(excess_kurtosis(&[1.0, 2.0, 3.0]), None);
}

#[test]
fn a_flat_series_has_no_shape() {
    assert_near(sample_sd(&[3.0, 3.0, 3.0, 3.0]), 0.0, 0.0);
    assert_eq!(skew(&[3.0, 3.0, 3.0, 3.0]), None);
    assert_eq!(kurtosis(&[3.0, 3.0, 3.0, 3.0]), None);
    assert_eq!(autocorrelation(&[3.0, 3.0, 3.0, 3.0], 1), None);
}

#[test]
fn autocorrelation_worked_by_hand() {
    let values = [1.0, 2.0, 3.0, 4.0, 5.0];
    assert_near(autocorrelation(&values, 1), 0.4, 1e-15);
    assert_near(autocorrelation(&values, 0), 1.0, 1e-15);
    assert_eq!(autocorrelation(&values, 5), None);
}

#[test]
fn paise_become_floats_without_changing() {
    assert_eq!(floats(&[-5, 0, 7]), vec![-5.0, 0.0, 7.0]);
}
