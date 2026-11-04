use super::super::fixture::{assert_near, assert_reference, trade_nets};
use super::*;

const NETS: [i128; 5] = [300, -100, 0, 200, -100];

#[test]
fn the_edge_worked_by_hand() {
    assert_near(payoff_ratio(&NETS), 2.5, 1e-15);
    assert_near(profit_factor(&NETS), 2.5, 1e-15);
    assert_near(expectancy(&NETS), 60.0, 1e-15);
    let sd = (132_000.0f64 / 4.0).sqrt();
    assert_near(system_quality_number(&NETS), 5f64.sqrt() * 60.0 / sd, 1e-14);
}

#[test]
fn no_loss_has_no_ratio_and_no_win_has_a_true_zero() {
    assert_eq!(profit_factor(&[10, 20]), None);
    assert_eq!(payoff_ratio(&[10, 20]), None);
    assert_eq!(payoff_ratio(&[-10, -20]), None);
    assert_near(profit_factor(&[-10, -20]), 0.0, 0.0);
    assert_eq!(profit_factor(&[0, 0]), None);
}

#[test]
fn too_few_trades_are_unknown() {
    assert_eq!(expectancy(&[]), None);
    assert_eq!(system_quality_number(&[5]), None);
    assert_eq!(system_quality_number(&[5, 5, 5]), None);
}

#[test]
fn nano_paise_beyond_an_i64_keep_their_ratios() {
    let scale = 1_000_000_000_000_000_000_000i128;
    let nets: Vec<i128> = NETS.iter().map(|net| net * scale).collect();
    assert_near(profit_factor(&nets), 2.5, 1e-14);
    assert_near(payoff_ratio(&nets), 2.5, 1e-14);
}

#[test]
fn the_edge_matches_its_references() {
    let nets = trade_nets();
    assert_reference("trades", "payoff_ratio", payoff_ratio(&nets));
    assert_reference("trades", "profit_factor", profit_factor(&nets));
    assert_reference("trades", "expectancy", expectancy(&nets));
    assert_reference("trades", "sqn", system_quality_number(&nets));
}
