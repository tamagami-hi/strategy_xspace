use super::super::fixture::{assert_near, assert_reference, net, trade_nets};
use super::*;

#[test]
fn a_zero_ends_either_streak() {
    let outcomes: [i64; 7] = [1, 1, -1, 0, -1, -1, 2];
    assert_eq!(
        longest_streaks(&outcomes),
        Some(Streaks { wins: 2, losses: 2 })
    );
}

#[test]
fn no_outcomes_have_no_streaks() {
    let none: [i64; 0] = [];
    assert_eq!(longest_streaks(&none), None);
}

#[test]
fn the_streaks_match_their_references() {
    let trades = longest_streaks(&trade_nets()).expect("known");
    assert_reference("trades", "streak_win_trades", Some(trades.wins as f64));
    assert_reference("trades", "streak_loss_trades", Some(trades.losses as f64));
    let days = longest_streaks(&net()).expect("known");
    assert_reference("days", "streak_win_days", Some(days.wins as f64));
    assert_reference("days", "streak_loss_days", Some(days.losses as f64));
}

#[test]
fn runs_as_many_as_expected_score_zero() {
    assert_near(runs_test_p(&[1i64, 1, -1, -1, 1, -1]), 1.0, 1e-14);
}

#[test]
fn clustered_outcomes_worked_by_hand() {
    assert_near(runs_test_p(&[1i64, 1, 1, -1, -1, -1]), 0.067_889_154, 1e-8);
}

#[test]
fn a_zero_is_neither_and_leaves_the_sequence() {
    let plain = runs_test_p(&[1i64, 1, 1, -1, -1, -1]);
    let flat = runs_test_p(&[1i64, 0, 1, 1, 0, -1, -1, 0, -1]);
    assert_eq!(plain, flat);
}

#[test]
fn one_sided_or_tiny_sequences_have_no_test() {
    assert_eq!(runs_test_p(&[1i64, 2, 3]), None);
    assert_eq!(runs_test_p(&[-1i64, -2]), None);
    assert_eq!(runs_test_p(&[1i64, -1]), None);
    let none: [i64; 0] = [];
    assert_eq!(runs_test_p(&none), None);
}

#[test]
fn the_runs_test_matches_statsmodels() {
    assert_reference("trades", "runs_test_p", runs_test_p(&trade_nets()));
}
