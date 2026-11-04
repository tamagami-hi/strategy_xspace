use super::super::annual::{excess_returns, sessions_per_year};
use super::super::fixture::{
    assert_near, assert_reference, capital, days, expected, net, rates, trade_nets,
};
use super::*;

fn fixture_sample() -> SharpeSample {
    let days = days();
    let annual = sessions_per_year(days.len(), days[0].date, days[days.len() - 1].date);
    let annual = annual.expect("a calendar");
    let excess = excess_returns(&net(), capital(), &rates(), annual).expect("known");
    SharpeSample::of(&excess.values).expect("a sample")
}

fn normal_sample(daily_sharpe: f64, sessions: usize) -> SharpeSample {
    SharpeSample {
        daily_sharpe,
        skew: 0.0,
        kurtosis: 3.0,
        sessions,
    }
}

#[test]
fn the_lag_rule_of_thumb() {
    assert_eq!(newey_west_lags(68), 3);
    assert_eq!(newey_west_lags(100), 4);
    assert_eq!(newey_west_lags(0), 0);
}

#[test]
fn newey_west_worked_by_hand() {
    assert_near(newey_west_t(&[1.0, 2.0, 3.0, 4.0], 1), 4.0, 1e-13);
}

#[test]
fn newey_west_at_lag_zero_is_the_plain_t_over_n() {
    let expected = 2.5 / (1.25f64 / 4.0).sqrt();
    assert_near(newey_west_t(&[1.0, 2.0, 3.0, 4.0], 0), expected, 1e-13);
}

#[test]
fn newey_west_without_enough_days_is_unknown() {
    assert_eq!(newey_west_t(&[1.0], 0), None);
    assert_eq!(newey_west_t(&[1.0, 2.0, 3.0], 3), None);
    assert_eq!(newey_west_t(&[2.0, 2.0, 2.0], 1), None);
}

#[test]
fn newey_west_matches_statsmodels() {
    let net: Vec<f64> = net().iter().map(|value| *value as f64).collect();
    let found = newey_west_t(&net, newey_west_lags(net.len()));
    assert_reference("inference", "newey_west_t", found);
}

#[test]
fn the_small_sample_correction_is_the_only_gap_to_statsmodels_default() {
    let all = expected();
    let plain = all["inference"]["newey_west_t"]["value"]
        .as_f64()
        .expect("t");
    let corrected = all["inference"]["newey_west_t_small_sample"]["value"]
        .as_f64()
        .expect("t");
    assert_near(Some(corrected), plain * (67.0f64 / 68.0).sqrt(), 1e-10);
}

#[test]
fn the_sample_matches_its_references() {
    let sample = fixture_sample();
    assert_reference(
        "inference",
        "excess_daily_sharpe",
        Some(sample.daily_sharpe),
    );
    assert_reference("inference", "excess_skew", Some(sample.skew));
    assert_reference("inference", "excess_kurtosis_plain", Some(sample.kurtosis));
    assert_eq!(sample.sessions, 68);
}

#[test]
fn the_standard_errors_match_their_references() {
    let sample = fixture_sample();
    assert_reference("inference", "sharpe_se_lo", sample.se_lo());
    assert_reference("inference", "sharpe_se_mo", sample.se_mertens_opdyke());
}

#[test]
fn lo_standard_error_worked_by_hand() {
    assert_near(
        normal_sample(0.2, 100).se_lo(),
        (1.02f64 / 100.0).sqrt(),
        1e-15,
    );
}

#[test]
fn mertens_opdyke_widens_for_negative_skew_and_fat_tails() {
    let plain = normal_sample(0.2, 100).se_mertens_opdyke().expect("known");
    let short_premium = SharpeSample {
        skew: -2.0,
        kurtosis: 10.0,
        ..normal_sample(0.2, 100)
    };
    let expected = ((1.0 + 2.0 * 0.2 + 9.0 / 4.0 * 0.04) / 99.0f64).sqrt();
    assert_near(short_premium.se_mertens_opdyke(), expected, 1e-14);
    assert!(short_premium.se_mertens_opdyke().expect("known") > plain);
}

#[test]
fn psr_matches_its_reference_and_the_track_record_too() {
    let sample = fixture_sample();
    assert_reference("inference", "psr_0", sample.probabilistic(0.0));
    assert_reference("inference", "min_trl", sample.min_track_record(0.0, 0.95));
}

#[test]
fn the_plans_short_history_example() {
    let daily = 3.2 / 250f64.sqrt();
    assert_near(normal_sample(daily, 68).probabilistic(0.0), 0.95, 0.001);
}

#[test]
fn the_papers_track_record_example() {
    let year = 252f64.sqrt();
    let sample = normal_sample(2.0 / year, 0);
    let observations = sample.min_track_record(1.0 / year, 0.95);
    assert_near(observations.map(|found| found / 252.0), 2.73, 0.005);
}

#[test]
fn the_references_session_counts() {
    let daily = 2.0 / 250f64.sqrt();
    assert_near(
        normal_sample(daily, 0).min_track_record(0.0, 0.95),
        171.0,
        1.0,
    );
    let skewed = SharpeSample {
        skew: -2.0,
        kurtosis: 10.0,
        ..normal_sample(daily, 0)
    };
    assert_near(skewed.min_track_record(0.0, 0.95), 219.0, 1.0);
}

#[test]
fn no_edge_has_no_track_record_length() {
    assert_eq!(normal_sample(0.1, 68).min_track_record(0.1, 0.95), None);
    assert_eq!(normal_sample(-0.1, 68).min_track_record(0.0, 0.95), None);
    assert_eq!(normal_sample(0.1, 68).min_track_record(0.0, 1.0), None);
}

#[test]
fn an_impossible_spread_or_sample_is_unknown() {
    let broken = SharpeSample {
        skew: 50.0,
        ..normal_sample(0.5, 68)
    };
    assert_eq!(broken.probabilistic(0.0), None);
    assert_eq!(broken.se_mertens_opdyke(), None);
    assert_eq!(broken.min_track_record(0.0, 0.95), None);
    assert_eq!(normal_sample(0.1, 1).probabilistic(0.0), None);
    assert_eq!(normal_sample(0.1, 1).se_mertens_opdyke(), None);
    assert_eq!(normal_sample(0.1, 0).se_lo(), None);
    assert_eq!(SharpeSample::of(&[0.1, 0.2, 0.3]), None);
    assert_eq!(SharpeSample::of(&[0.1, 0.1, 0.1, 0.1]), None);
}

#[test]
fn clopper_pearson_closed_forms_at_the_edges() {
    let top = 1.0 - 0.025f64.powf(0.1);
    assert_eq!(clopper_pearson(0, 10, 0.95).map(|found| found.0), Some(0.0));
    assert_near(
        clopper_pearson(0, 10, 0.95).map(|found| found.1),
        top,
        1e-10,
    );
    assert_eq!(
        clopper_pearson(10, 10, 0.95).map(|found| found.1),
        Some(1.0)
    );
    assert_near(
        clopper_pearson(10, 10, 0.95).map(|found| found.0),
        1.0 - top,
        1e-10,
    );
}

#[test]
fn clopper_pearson_matches_scipy() {
    let nets = trade_nets();
    let wins = nets.iter().filter(|net| **net > 0).count();
    let found = clopper_pearson(wins, nets.len(), 0.95);
    assert_reference("trades", "win_rate_ci_lo", found.map(|found| found.0));
    assert_reference("trades", "win_rate_ci_hi", found.map(|found| found.1));
}

#[test]
fn clopper_pearson_without_trials_or_a_confidence_is_unknown() {
    assert_eq!(clopper_pearson(0, 0, 0.95), None);
    assert_eq!(clopper_pearson(5, 4, 0.95), None);
    assert_eq!(clopper_pearson(1, 4, 1.0), None);
    assert_eq!(clopper_pearson(1, 4, 0.0), None);
}
