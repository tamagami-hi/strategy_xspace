use super::super::cscv::cscv;
use super::super::fixture::{assert_near, numbers, parsed, series};
use super::*;
use serde_json::Value;

const FIXTURE: &str = include_str!("../../../fixtures/validation/cpcv.json");
const ZEROED: &str = include_str!("../../../fixtures/validation/cscv.json");
const TOLERANCE: f64 = 1e-9;
const PAPER_PATHS: usize = 6_435;

fn zeroed() -> Vec<Vec<f64>> {
    let figures = parsed(ZEROED);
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

fn assert_case(trials: &[Vec<f64>], case: &Value) {
    let groups = case["groups"].as_u64().expect("the groups") as usize;
    let found = cscv(trials, groups).expect("known");
    let paths = path_sharpes(trials, &found).expect("known");
    let wanted = numbers(&case["paths"]);
    assert_eq!(paths.len(), wanted.len(), "S = {groups}");
    for (at, (one, other)) in paths.iter().zip(&wanted).enumerate() {
        assert_eq!(one.path, at as i32);
        assert_near(one.sharpe, *other, TOLERANCE, "path");
    }
    let figure = summary(&paths, groups).expect("known");
    assert_eq!(figure.paths, wanted.len());
    assert_eq!(figure.groups, groups);
    assert_near(figure.median, number(case, "median"), TOLERANCE, "median");
    assert_near(
        figure.below_zero,
        number(case, "below_zero"),
        TOLERANCE,
        "share",
    );
    match case["spread"].as_f64() {
        Some(spread) => assert_near(figure.spread.expect("known"), spread, TOLERANCE, "spread"),
        None => assert_eq!(figure.spread, None),
    }
}

#[test]
fn each_group_count_equals_the_paths_a_script_assembled_day_by_day() {
    let figures = parsed(FIXTURE);
    for case in figures["cases"].as_array().expect("the cases") {
        assert_case(&series(), case);
    }
}

#[test]
fn a_path_with_no_trade_reads_a_sharpe_of_zero_in_the_same_assembly() {
    let figures = parsed(FIXTURE);
    for case in figures["flat"].as_array().expect("the flat cases") {
        assert_case(&zeroed(), case);
    }
}

#[test]
fn the_paper_s_sixteen_groups_give_k_times_the_splits_over_n_paths() {
    let trials = series();
    let found = cscv(&trials, 16).expect("known");
    let paths = path_sharpes(&trials, &found).expect("known");
    assert_eq!(paths.len(), PAPER_PATHS);
    assert_eq!(paths.len(), 8 * found.splits.len() / 16);
}

#[test]
fn a_path_of_every_trial_flat_reads_zero() {
    let flat = vec![0.0; 8];
    let trials = vec![flat.clone(), flat];
    let found = cscv(&trials, 2).expect("known");
    let paths = path_sharpes(&trials, &found).expect("known");
    assert_eq!(
        paths,
        [PathSharpe {
            path: 0,
            sharpe: 0.0
        }]
    );
}

#[test]
fn a_path_of_one_amount_other_than_zero_has_no_sharpe_ratio() {
    let level = vec![3.0; 8];
    let trials = vec![level.clone(), level];
    let found = Cscv {
        groups: 2,
        pbo: 0.0,
        selections: Vec::new(),
        splits: vec![vec![0], vec![1]],
        chosen: vec![0, 1],
    };
    assert_eq!(path_sharpes(&trials, &found), Err(CscvError::ConstantHalf));
}

#[test]
fn no_path_has_no_summary() {
    assert_eq!(summary(&[], 4), None);
}

#[test]
fn one_path_has_no_spread() {
    let one = [PathSharpe {
        path: 0,
        sharpe: -0.25,
    }];
    let figure = summary(&one, 2).expect("known");
    assert_eq!(figure.spread, None);
    assert_eq!((figure.median, figure.below_zero), (-0.25, 1.0));
}

#[test]
fn a_stop_ends_the_paths_at_their_next_split() {
    let trials = series();
    let found = cscv(&trials, 4).expect("known");
    let stopped = AtomicBool::new(true);
    assert_eq!(
        path_sharpes_until(&trials, &found, &stopped),
        Err(CscvError::Stopped)
    );
    let running = AtomicBool::new(false);
    assert_eq!(
        path_sharpes_until(&trials, &found, &running),
        path_sharpes(&trials, &found)
    );
}
