use super::super::fixture::{close, expected};
use super::*;

fn rows(key: &str) -> Vec<Vec<f64>> {
    expected()["distribution"][key]
        .as_array()
        .expect("rows")
        .iter()
        .map(|row| {
            row.as_array()
                .expect("a row")
                .iter()
                .map(|value| value.as_f64().expect("a number"))
                .collect()
        })
        .collect()
}

#[test]
fn the_normal_cdf_matches_scipy() {
    for row in rows("normal_cdf") {
        let found = normal_cdf(row[0]);
        assert!(close(found, row[1], 1e-14), "{found:e} against {row:?}");
    }
}

#[test]
fn the_normal_quantile_matches_scipy() {
    for row in rows("normal_quantile") {
        let found = normal_quantile(row[0]).expect("known");
        assert!((found - row[1]).abs() <= 1e-11, "{found} against {row:?}");
    }
}

#[test]
fn the_incomplete_beta_matches_scipy() {
    for row in rows("regularised_beta") {
        let found = regularised_beta(row[0], row[1], row[2]).expect("known");
        assert!(close(found, row[3], 1e-11), "{found} against {row:?}");
    }
}

#[test]
fn the_beta_quantile_matches_scipy() {
    for row in rows("beta_quantile") {
        let found = beta_quantile(row[0], row[1], row[2]).expect("known");
        assert!(close(found, row[3], 1e-11), "{found} against {row:?}");
    }
}

#[test]
fn the_cdf_keeps_its_symmetry_and_its_far_tails() {
    assert_eq!(normal_cdf(0.0), 0.5);
    assert_eq!(normal_cdf(-40.0), 0.0);
    assert_eq!(normal_cdf(40.0), 1.0);
    assert!(close(normal_cdf(-1.0) + normal_cdf(1.0), 1.0, 1e-15));
}

#[test]
fn a_share_outside_zero_and_one_is_refused() {
    assert_eq!(normal_quantile(0.0), None);
    assert_eq!(normal_quantile(1.0), None);
    assert_eq!(normal_quantile(f64::NAN), None);
    assert_eq!(regularised_beta(-0.1, 1.0, 1.0), None);
    assert_eq!(regularised_beta(0.5, 0.0, 1.0), None);
    assert_eq!(beta_quantile(0.0, 2.0, 3.0), None);
    assert_eq!(beta_quantile(0.5, 2.0, -3.0), None);
}

#[test]
fn the_beta_ends_are_exact() {
    assert_eq!(regularised_beta(0.0, 2.0, 3.0), Some(0.0));
    assert_eq!(regularised_beta(1.0, 2.0, 3.0), Some(1.0));
}
