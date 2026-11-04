use super::super::annual::{excess_returns, sessions_per_year};
use super::super::fixture::{assert_near, assert_reference, capital, days, net, rates};
use super::super::periods::month_totals;
use super::*;

const SERIES: [i64; 5] = [200, -100, 300, 0, -200];
const PLAIN: [f64; 5] = [0.02, -0.01, 0.03, 0.0, -0.02];
const YEAR: f64 = 252.0;

fn with_rate() -> Vec<f64> {
    PLAIN.iter().map(|value| value - 0.0001).collect()
}

fn fixture_excess() -> (Vec<f64>, f64) {
    let days = days();
    let last = days[days.len() - 1].date;
    let annual = sessions_per_year(days.len(), days[0].date, last).expect("a calendar");
    let excess = excess_returns(&net(), capital(), &rates(), annual).expect("known");
    (excess.values, annual)
}

#[test]
fn sharpe_worked_by_hand_without_a_rate() {
    let expected = 0.004 / 0.00043f64.sqrt() * YEAR.sqrt();
    assert_near(sharpe(&PLAIN, YEAR), expected, 1e-12);
    assert_near(daily_sharpe(&PLAIN), 0.004 / 0.00043f64.sqrt(), 1e-13);
}

#[test]
fn sharpe_worked_by_hand_with_a_rate() {
    let expected = 0.0039 / 0.00043f64.sqrt() * YEAR.sqrt();
    assert_near(sharpe(&with_rate(), YEAR), expected, 1e-12);
}

#[test]
fn sortino_worked_by_hand_without_a_rate() {
    assert_near(sortino(&PLAIN, YEAR), 0.4 * YEAR.sqrt(), 1e-12);
}

#[test]
fn sortino_worked_by_hand_with_a_rate() {
    let downside = (0.000_506_03f64 / 5.0).sqrt();
    assert_near(
        sortino(&with_rate(), YEAR),
        0.0039 / downside * YEAR.sqrt(),
        1e-11,
    );
}

#[test]
fn calmar_worked_by_hand_needs_no_capital() {
    assert_near(calmar(&SERIES, YEAR), 252.0 * 40.0 / 200.0, 1e-12);
}

#[test]
fn a_ratio_with_no_denominator_is_unknown() {
    assert_eq!(sharpe(&[0.01, 0.01, 0.01], YEAR), None);
    assert_eq!(sharpe(&[0.01], YEAR), None);
    assert_eq!(sortino(&[0.01, 0.02], YEAR), None);
    assert_eq!(sortino(&[0.01], YEAR), None);
    assert_eq!(calmar(&[10, 20], YEAR), None);
    assert_eq!(calmar(&[], YEAR), None);
    assert_eq!(recovery_factor(&[10, 20],), None);
    assert_eq!(omega(&[10, 20], 0), None);
    assert_eq!(gain_to_pain(&[10, 20]), None);
    assert_eq!(ulcer_index(&[], 1_000), None);
    assert_eq!(ulcer_index(&[10], 0), None);
    assert_eq!(ulcer_performance(&PLAIN, YEAR, 0.0), None);
}

#[test]
fn lo_scale_is_lo_table_two() {
    assert_near(lo_scale(12.0, &[]), 12f64.sqrt(), 1e-14);
    let rho: Vec<f64> = (1..=11).map(|lag| 0.2f64.powi(lag)).collect();
    assert_near(lo_scale(12.0, &rho), 2.88, 0.005);
}

#[test]
fn lo_scale_with_no_variance_left_is_unknown() {
    assert_eq!(lo_scale(12.0, &[-0.9, -0.9, -0.9]), None);
    assert_eq!(lo_scale(0.0, &[]), None);
}

#[test]
fn lo_scale_stops_at_the_last_lag_of_the_year() {
    let rho = [0.1, 0.1, 0.1, 0.1];
    let radicand: f64 = 2.5 + 2.0 * (1.5 * 0.1 + 0.5 * 0.1);
    assert_near(lo_scale(2.5, &rho), 2.5 / radicand.sqrt(), 1e-14);
}

#[test]
fn omega_worked_by_hand() {
    assert_near(omega(&[3, -1, 2], 1), 1.5, 1e-15);
    assert_near(omega(&[3, -1, 2], 0), 5.0, 1e-15);
}

#[test]
fn gain_to_pain_worked_by_hand() {
    assert_near(gain_to_pain(&[300, -100, 200, -100]), 1.5, 1e-15);
}

#[test]
fn recovery_factor_worked_by_hand() {
    assert_near(recovery_factor(&SERIES), 200.0 / 200.0, 1e-15);
}

#[test]
fn ulcer_index_is_percent_of_the_capital_worked_by_hand() {
    assert_near(
        ulcer_index(&[-100, 100, -200], 1_000),
        (500.0f64 / 3.0).sqrt(),
        1e-12,
    );
}

#[test]
fn ulcer_performance_is_annual_excess_percent_over_the_index() {
    assert_near(
        ulcer_performance(&PLAIN, YEAR, 2.0),
        100.0 * 252.0 * 0.004 / 2.0,
        1e-11,
    );
}

#[test]
fn the_ratios_match_their_references() {
    let (excess, annual) = fixture_excess();
    let net = net();
    let months: Vec<i128> = month_totals(&days()).into_values().collect();
    assert_reference("ratios", "sharpe", sharpe(&excess, annual));
    assert_reference("ratios", "sortino", sortino(&excess, annual));
    assert_reference("ratios", "calmar", calmar(&net, annual));
    assert_reference("ratios", "omega_0", omega(&net, 0));
    assert_reference("ratios", "gain_to_pain", gain_to_pain(&months));
    assert_reference("ratios", "recovery_factor", recovery_factor(&net));
    let ulcer = ulcer_index(&net, capital());
    assert_reference("ratios", "ulcer_index", ulcer);
    let performance = ulcer_performance(&excess, annual, ulcer.expect("known"));
    assert_reference("ratios", "ulcer_performance", performance);
}

#[test]
fn the_sharpe_with_no_rate_matches_its_reference() {
    let (_, annual) = fixture_excess();
    let none = vec![None; net().len()];
    let plain = excess_returns(&net(), capital(), &none, annual).expect("known");
    assert!(!plain.deducted);
    assert_reference("ratios", "sharpe_of_pnl", sharpe(&plain.values, annual));
}

#[test]
fn lo_correction_matches_its_reference() {
    let (excess, annual) = fixture_excess();
    let lags = super::super::inference::newey_west_lags(excess.len());
    assert_reference("ratios", "sharpe_lo_lags", Some(lags as f64));
    assert_reference("ratios", "sharpe_lo", sharpe_lo(&excess, annual, lags));
}

#[test]
fn zero_lags_leaves_the_plain_annualisation() {
    assert_near(
        sharpe_lo(&PLAIN, YEAR, 0),
        sharpe(&PLAIN, YEAR).expect("known"),
        1e-12,
    );
}

#[test]
fn a_flat_day_stays_in_every_count() {
    assert_near(
        sortino(&[0.02, -0.01, 0.0, 0.0], YEAR),
        0.0025 / (0.0001f64 / 4.0).sqrt() * YEAR.sqrt(),
        1e-12,
    );
}

#[test]
fn more_lags_than_days_are_unknown() {
    assert_eq!(sharpe_lo(&PLAIN, YEAR, 5), None);
}
