use super::super::fixture::{assert_near, numbers, parsed, series};
use super::*;
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../fixtures/validation/deflated.json");
const TOLERANCE: f64 = 1e-9;
const QUOTED_TO_FOUR_PLACES: f64 = 5e-5;
const QUOTED_TO_THREE_PLACES: f64 = 5e-4;
const ANNUAL_DAYS: f64 = 250.0;

fn expected() -> Value {
    parsed(FIXTURE)
}

fn sharpe_of(values: &[f64]) -> f64 {
    SharpeSample::of(values).expect("a sample").daily_sharpe
}

fn best_sample() -> SharpeSample {
    let at = expected()["best"].as_u64().expect("the best") as usize;
    SharpeSample::of(&series()[at]).expect("a sample")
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
fn the_papers_example_gives_its_benchmark_and_its_probability() {
    let sample = SharpeSample {
        daily_sharpe: 2.5 / ANNUAL_DAYS.sqrt(),
        skew: -3.0,
        kurtosis: 10.0,
        sessions: 1250,
    };
    let found = deflated(&sample, 100.0, 0.5 / ANNUAL_DAYS).expect("known");
    assert_near(found.benchmark, 0.1132, QUOTED_TO_FOUR_PLACES, "benchmark");
    assert_near(found.probability, 0.9004, QUOTED_TO_FOUR_PLACES, "dsr");
}

#[test]
fn the_false_strategy_theorem_gives_the_references_maxima() {
    for (trials, wanted) in [(10.0, 1.575), (100.0, 2.531), (1000.0, 3.255)] {
        let found = expected_max(trials).expect("known");
        assert_near(found, wanted, QUOTED_TO_THREE_PLACES, "expected maximum");
        assert!(
            found < (2.0 * trials.ln()).sqrt(),
            "above its bound at {trials}"
        );
    }
}

#[test]
fn five_years_hold_forty_five_trials_and_no_more_at_an_annual_sharpe_of_one() {
    let forty_five = min_backtest_years(45.0, 1.0).expect("known");
    let forty_six = min_backtest_years(46.0, 1.0).expect("known");
    assert!(forty_five < 5.0, "{forty_five}");
    assert!(forty_six > 5.0, "{forty_six}");
    assert!(forty_five < 2.0 * 45.0_f64.ln());
}

#[test]
fn the_trials_sharpe_ratios_and_their_variance_equal_numpys() {
    let wanted = numbers(&expected()["sharpes"]);
    let found: Vec<f64> = series().iter().map(|one| sharpe_of(one)).collect();
    for (one, other) in found.iter().zip(&wanted) {
        assert_near(*one, *other, TOLERANCE, "sharpe");
    }
    let variance = sharpe_variance(&found).expect("known");
    let wanted = expected()["variance"].as_f64().expect("a number");
    assert_near(variance, wanted, TOLERANCE, "variance");
}

#[test]
fn the_average_correlation_equals_numpys_over_every_pair() {
    let found = average_correlation(&series()).expect("known");
    let wanted = expected()["average_correlation"]
        .as_f64()
        .expect("a number");
    assert_near(found, wanted, TOLERANCE, "average correlation");
}

#[test]
fn each_family_size_gives_scipys_deflated_sharpe_and_backtest_length() {
    let figures = expected();
    let correlation = figures["average_correlation"].as_f64().expect("a number");
    let variance = figures["variance"].as_f64().expect("a number");
    let annual = figures["annual_sharpe"].as_f64().expect("a number");
    for family in figures["families"].as_array().expect("the families") {
        let number = |name: &str| family[name].as_f64().expect("a number");
        let effective = effective_trials(number("trials"), correlation);
        assert_near(effective, number("effective"), TOLERANCE, "effective");
        let found = deflated(&best_sample(), effective, variance).expect("known");
        assert_near(found.benchmark, number("benchmark"), TOLERANCE, "benchmark");
        assert_near(found.probability, number("deflated"), TOLERANCE, "dsr");
        let years = min_backtest_years(effective, annual).expect("known");
        assert_near(years, number("min_backtest_years"), TOLERANCE, "years");
    }
}

#[test]
fn more_trials_raise_the_benchmark_and_lower_the_deflated_sharpe() {
    let sample = normal_sample(0.2, 250);
    let few = deflated(&sample, 10.0, 0.01).expect("known");
    let many = deflated(&sample, 1000.0, 0.01).expect("known");
    assert!(many.benchmark > few.benchmark);
    assert!(many.probability < few.probability);
}

#[test]
fn perfectly_correlated_trials_count_as_one_and_independent_ones_as_all() {
    assert_near(effective_trials(40.0, 1.0), 1.0, TOLERANCE, "one");
    assert_near(effective_trials(40.0, 0.0), 40.0, TOLERANCE, "all");
}

#[test]
fn one_trial_or_fewer_has_no_expected_maximum() {
    assert_eq!(expected_max(1.0), None);
    assert_eq!(expected_max(0.5), None);
    assert_eq!(deflated(&normal_sample(0.2, 250), 1.0, 0.01), None);
    assert_eq!(min_backtest_years(1.0, 1.0), None);
}

#[test]
fn a_variance_that_cannot_be_is_unknown() {
    assert_eq!(deflated(&normal_sample(0.2, 250), 10.0, -0.01), None);
    assert_eq!(deflated(&normal_sample(0.2, 250), 10.0, f64::NAN), None);
}

#[test]
fn one_sharpe_ratio_has_no_variance() {
    assert_eq!(sharpe_variance(&[0.2]), None);
}

#[test]
fn a_backtest_length_needs_a_positive_sharpe_to_avoid() {
    assert_eq!(min_backtest_years(45.0, 0.0), None);
    assert_eq!(min_backtest_years(45.0, -1.0), None);
}

#[test]
fn flat_trials_are_left_out_of_the_average_correlation_and_change_nothing_in_it() {
    let mut trials = series();
    let wanted = average_correlation(&trials).expect("known");
    let days = trials[0].len();
    trials.insert(3, vec![0.0; days]);
    trials.push(vec![0.0; days]);
    let found = average_correlation(&trials).expect("known");
    assert_near(found, wanted, TOLERANCE, "average correlation");
}

#[test]
fn fewer_than_two_trials_that_vary_have_no_correlation() {
    assert_eq!(average_correlation(&[vec![1.0, 2.0, 4.0]]), None);
    let flat = vec![vec![1.0, 2.0, 4.0], vec![3.0, 3.0, 3.0]];
    assert_eq!(average_correlation(&flat), None);
    let ragged = vec![vec![1.0, 2.0, 4.0], vec![3.0, 1.0]];
    assert_eq!(average_correlation(&ragged), None);
}
