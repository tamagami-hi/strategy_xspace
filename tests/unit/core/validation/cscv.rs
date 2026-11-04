use super::super::fixture::{assert_near, parsed, series};
use super::*;
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../fixtures/validation/cscv.json");
const TOLERANCE: f64 = 1e-9;
const NOISE: [f64; 8] = [1.0, -2.0, 3.0, -1.5, 2.5, -3.5, 0.5, -0.25];

fn cases() -> Vec<Value> {
    let figures = parsed(FIXTURE);
    figures["cases"].as_array().expect("the cases").clone()
}

fn zeroed() -> Vec<Vec<f64>> {
    let figures = parsed(FIXTURE);
    let mut trials = series();
    for one in figures["zeroed"].as_array().expect("the zeroed") {
        let place = |name: &str| one[name].as_u64().expect("a place") as usize;
        trials[place("trial")][place("from")..place("to")].fill(0.0);
    }
    trials
}

fn number(values: &Value, name: &str) -> f64 {
    values[name].as_f64().expect("a number")
}

fn varied(lift: f64, scale: f64) -> Vec<f64> {
    NOISE.iter().map(|one| lift + scale * one).collect()
}

fn spaced(first: f64, second: f64) -> Vec<f64> {
    let half = |centre: f64| [centre - 1.0, centre + 1.0, centre - 1.0, centre + 1.0];
    half(first).into_iter().chain(half(second)).collect()
}

#[test]
fn every_group_count_equals_the_written_out_algorithm() {
    let trials = series();
    for case in cases() {
        let groups = case["groups"].as_u64().expect("the groups") as usize;
        let found = cscv(&trials, groups).expect("known");
        let wanted = case["combinations"].as_u64().expect("the count") as usize;
        assert_eq!(found.groups, groups);
        assert_eq!(found.selections.len(), wanted, "{groups}");
        assert_near(found.pbo, number(&case, "pbo"), TOLERANCE, "pbo");
        let logits = found.selections.iter().map(|one| one.logit).sum::<f64>();
        assert_near(logits, number(&case, "logit_sum"), TOLERANCE, "logits");
    }
}

#[test]
fn each_combination_in_order_equals_the_written_out_algorithm() {
    let trials = series();
    for case in cases() {
        let Some(listed) = case["splits"].as_array() else {
            continue;
        };
        let groups = case["groups"].as_u64().expect("the groups") as usize;
        let found = cscv(&trials, groups).expect("known");
        for (one, wanted) in found.selections.iter().zip(listed) {
            let inside = number(wanted, "in_sample");
            assert_near(one.in_sample, inside, TOLERANCE, "in-sample");
            let outside = number(wanted, "out_of_sample");
            assert_near(one.out_of_sample, outside, TOLERANCE, "out-of-sample");
            assert_near(one.logit, number(wanted, "logit"), TOLERANCE, "logit");
        }
    }
}

#[test]
fn the_papers_group_count_gives_its_twelve_thousand_eight_hundred_and_seventy_splits() {
    let found = cscv(&series(), PAPER_GROUPS).expect("known");
    assert_eq!(found.selections.len(), 12_870);
}

#[test]
fn a_trial_that_leads_in_every_group_is_never_overfit() {
    let trials = vec![varied(50.0, 0.1), varied(0.0, 1.0), varied(-1.0, 2.0)];
    let found = cscv(&trials, 4).expect("known");
    assert_eq!(found.pbo, 0.0);
    assert!(found.selections.iter().all(|one| one.logit > 0.0));
}

#[test]
fn two_trials_that_each_win_only_one_half_are_always_overfit() {
    let first_half = vec![5.0, 6.0, 4.0, 5.0, -5.0, -6.0, -4.0, -5.0];
    let second_half: Vec<f64> = first_half.iter().rev().copied().collect();
    let found = cscv(&[first_half, second_half], 2).expect("known");
    assert_eq!(found.selections.len(), 2);
    assert_eq!(found.pbo, 1.0);
}

#[test]
fn a_selection_at_the_median_rank_counts_as_overfit() {
    let trials = [spaced(3.0, 2.0), spaced(2.0, 3.0), spaced(1.0, 1.0)];
    let found = cscv(&trials, 2).expect("known");
    for one in &found.selections {
        assert_near(one.logit, 0.0, TOLERANCE, "the second of three");
    }
    assert_eq!(found.pbo, 1.0);
}

#[test]
fn a_half_far_from_the_trial_s_own_mean_keeps_its_own_sharpe() {
    let far = 2e12;
    let lead = vec![0.0, 1.0, 0.0, 1.0, far, far + 1.0, far, far + 1.0];
    let found = cscv(&[lead, varied(0.0, 1.0)], 2).expect("known");
    let near_half = 0.5 / (1.0_f64 / 3.0).sqrt();
    assert_near(
        found.selections[0].out_of_sample,
        near_half,
        TOLERANCE,
        "sharpe",
    );
}

#[test]
fn identical_trials_share_their_rank() {
    let trials = vec![varied(1.0, 1.0), varied(1.0, 1.0)];
    let found = cscv(&trials, 2).expect("known");
    for one in &found.selections {
        assert_near(one.logit, 0.0, TOLERANCE, "1.5 of 3 is the median");
    }
}

#[test]
fn odd_groups_or_more_groups_than_sessions_are_refused() {
    let trials = vec![varied(1.0, 1.0), varied(0.0, 1.0)];
    assert_eq!(
        cscv(&trials, 3),
        Err(CscvError::Split(SplitError::OddGroups(3)))
    );
    assert_eq!(
        cscv(&trials, 10),
        Err(CscvError::Split(SplitError::GroupsAboveDays {
            groups: 10,
            days: 8
        }))
    );
}

#[test]
fn more_splits_than_a_job_can_rank_are_refused() {
    let wide: Vec<f64> = (0..40).map(|day| f64::from(day % 7)).collect();
    let trials = vec![wide.clone(), wide.iter().rev().copied().collect()];
    assert!(matches!(
        cscv(&trials, 40),
        Err(CscvError::Split(SplitError::TooManySplits { .. }))
    ));
}

#[test]
fn a_stop_ends_a_long_run_at_its_next_split() {
    let trials = vec![varied(1.0, 1.0), varied(0.0, 1.0)];
    let stopped = AtomicBool::new(true);
    assert_eq!(cscv_until(&trials, 2, &stopped), Err(CscvError::Stopped));
    let running = AtomicBool::new(false);
    assert_eq!(cscv_until(&trials, 2, &running), cscv(&trials, 2));
}

#[test]
fn twenty_groups_are_the_most_a_request_may_ask_for() {
    assert_eq!(MOST_GROUPS, 20);
    assert_eq!(
        symmetric_splits(MOST_GROUPS, MOST_SPLITS).map(|all| all.len()),
        Ok(MOST_SPLITS)
    );
    assert!(symmetric_splits(MOST_GROUPS + 2, MOST_SPLITS).is_err());
}

#[test]
fn one_trial_cannot_be_ranked() {
    assert_eq!(cscv(&[varied(1.0, 1.0)], 2), Err(CscvError::TooFewTrials));
    assert_eq!(cscv(&[], 2), Err(CscvError::TooFewTrials));
}

#[test]
fn trials_of_different_lengths_do_not_form_a_matrix() {
    let trials = vec![varied(1.0, 1.0), vec![1.0, 2.0]];
    assert_eq!(cscv(&trials, 2), Err(CscvError::Ragged));
}

#[test]
fn a_trial_or_a_half_with_no_trade_reads_a_sharpe_of_zero_and_ties_share_their_rank() {
    let figures = parsed(FIXTURE);
    let trials = zeroed();
    for case in figures["flat"].as_array().expect("the flat cases") {
        let groups = case["groups"].as_u64().expect("the groups") as usize;
        let found = cscv(&trials, groups).expect("known");
        assert_near(found.pbo, number(case, "pbo"), TOLERANCE, "pbo");
        let logits = found.selections.iter().map(|one| one.logit).sum::<f64>();
        assert_near(logits, number(case, "logit_sum"), TOLERANCE, "logits");
        let listed = case["splits"].as_array().expect("the splits");
        for (one, wanted) in found.selections.iter().zip(listed) {
            let outside = number(wanted, "out_of_sample");
            assert_near(one.out_of_sample, outside, TOLERANCE, "out-of-sample");
            assert_near(one.logit, number(wanted, "logit"), TOLERANCE, "logit");
        }
    }
}

#[test]
fn the_flat_fixture_does_tie_a_chosen_trial_at_zero() {
    let found = cscv(&zeroed(), 2).expect("known");
    assert!(found.selections.iter().any(|one| one.out_of_sample == 0.0));
}

#[test]
fn a_half_of_one_constant_amount_that_is_not_zero_has_no_sharpe_ratio() {
    let mut level = varied(1.0, 1.0);
    level[..4].fill(0.25);
    let trials = vec![level, varied(0.0, 1.0)];
    assert_eq!(cscv(&trials, 2), Err(CscvError::ConstantHalf));
}

#[test]
fn a_half_of_one_session_has_no_sharpe_ratio() {
    let trials = vec![vec![1.0, 2.0], vec![2.0, 1.0]];
    assert_eq!(cscv(&trials, 2), Err(CscvError::ShortHalf));
}
