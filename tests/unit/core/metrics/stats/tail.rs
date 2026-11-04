use super::super::fixture::{assert_near, assert_reference, net};
use super::super::moments::floats;
use super::*;

#[test]
fn quantile_interpolates_as_numpy_does() {
    let sorted = [1.0, 2.0, 3.0, 4.0, 5.0];
    assert_near(quantile(&sorted, 0.25), 2.0, 1e-15);
    assert_near(quantile(&sorted, 0.1), 1.4, 1e-15);
    assert_near(quantile(&sorted, 0.0), 1.0, 0.0);
    assert_near(quantile(&sorted, 1.0), 5.0, 0.0);
    assert_eq!(quantile(&[], 0.5), None);
    assert_eq!(quantile(&sorted, 1.5), None);
}

#[test]
fn var_and_shortfall_worked_by_hand() {
    let pnl = [100, -100, 0, 50, -50, 150];
    assert_near(historical_var(&pnl, 0.05), 87.5, 1e-12);
    assert_near(expected_shortfall(&pnl, 0.05), 100.0, 1e-12);
    assert_near(expected_shortfall(&pnl, 0.5), 50.0, 1e-12);
}

#[test]
fn a_tail_of_flat_days_is_a_zero_loss_that_is_known() {
    let pnl = [0, 0, 0, 0, 0, 0, 0, 0, 0, 10];
    assert_near(historical_var(&pnl, 0.05), 0.0, 0.0);
    assert_near(expected_shortfall(&pnl, 0.05), 0.0, 0.0);
}

#[test]
fn cornish_fisher_worked_by_hand() {
    let z = -1.644_853_626_951_472_6f64;
    let adjusted = z + (z.powi(3) - 3.0 * z) * (-2.0) / 24.0;
    let expected = -(4.0f64 / 3.0).sqrt() * adjusted;
    assert_near(cornish_fisher_var(&[-1, 1, -1, 1], 0.05), expected, 1e-10);
}

#[test]
fn tail_ratio_worked_by_hand() {
    let pnl = [-100, -50, 0, 50, 100, 200, 300, 400, 500, 600, 700];
    assert_near(tail_ratio(&pnl), 650.0 / 75.0, 1e-12);
}

#[test]
fn jarque_bera_worked_by_hand() {
    let skew = 45.0 / 12.5f64.powf(1.5);
    let excess = 348.5 / 156.25 - 3.0;
    let statistic = 4.0 / 6.0 * (skew * skew + excess * excess / 4.0);
    let found = jarque_bera_p(&[1.0, 2.0, 3.0, 10.0]);
    assert_near(found, (-statistic / 2.0).exp(), 1e-14);
}

#[test]
fn a_tail_needs_two_days_and_a_share() {
    assert_eq!(historical_var(&[5], 0.05), None);
    assert_eq!(historical_var(&[], 0.05), None);
    assert_eq!(expected_shortfall(&[5], 0.05), None);
    assert_eq!(historical_var(&[5, 6], 0.0), None);
    assert_eq!(expected_shortfall(&[5, 6], 1.0), None);
    assert_eq!(cornish_fisher_var(&[1, 2, 3], 0.05), None);
    assert_eq!(cornish_fisher_var(&[1, 2, 3, 4], 1.0), None);
    assert_eq!(tail_ratio(&[5]), None);
    assert_eq!(tail_ratio(&[0, 0, 0, 0, 0, 0, 0, 0, 0, 10]), None);
    assert_eq!(jarque_bera_p(&[1.0, 2.0, 3.0]), None);
    assert_eq!(jarque_bera_p(&[2.0, 2.0, 2.0, 2.0]), None);
}

#[test]
fn the_tail_matches_its_references() {
    let net = net();
    assert_reference("tail", "var_95", historical_var(&net, 0.05));
    assert_reference("tail", "var_99", historical_var(&net, 0.01));
    assert_reference("tail", "es_95", expected_shortfall(&net, 0.05));
    assert_reference("tail", "es_95_definition", expected_shortfall(&net, 0.05));
    assert_reference("tail", "es_99", expected_shortfall(&net, 0.01));
    assert_reference("tail", "cf_var_95", cornish_fisher_var(&net, 0.05));
    assert_reference("tail", "tail_ratio", tail_ratio(&net));
}

#[test]
fn the_distribution_matches_scipy() {
    let values = floats(&net());
    assert_reference("tail", "jarque_bera_p", jarque_bera_p(&values));
    let skew = super::super::moments::skew(&values);
    let excess = super::super::moments::excess_kurtosis(&values);
    assert_reference("tail", "skew", skew);
    assert_reference("tail", "excess_kurtosis", excess);
}
