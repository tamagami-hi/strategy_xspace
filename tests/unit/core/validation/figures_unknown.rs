use super::super::fixture::dates;
use super::super::report::Unknown;
use super::tests::{SWEPT, scope};
use super::*;
use std::sync::atomic::Ordering;

#[test]
fn a_family_counted_above_its_series_leaves_the_family_s_figures_unknown() {
    let mut scope = scope();
    scope.family_trials = 13;
    let found = figures(&scope).figures;
    assert_eq!(found.family_left_out, 1);
    assert_eq!(found.deflated_sharpe.trials_total, 13);
    assert_eq!(found.deflated_sharpe.trials_left_out, 1);
    assert_eq!(found.deflated_sharpe.unknown, Some(Unknown::TrialLeftOut));
    assert_eq!(found.haircut.unknown, Some(Unknown::TrialLeftOut));
    assert_eq!(found.adjusted_p_values.unknown, Some(Unknown::TrialLeftOut));
    assert_eq!(found.backtest_length.unknown, Some(Unknown::TrialLeftOut));
    assert!(found.pbo.value.is_some());
}

#[test]
fn the_paths_of_a_scope_come_with_their_figure_and_its_sweep_s_counts() {
    let mut scope = scope();
    scope.groups = 4;
    let found = figures(&scope);
    let figure = found.figures.cpcv_paths.value.expect("known");
    assert_eq!((figure.paths, figure.groups), (3, 4));
    assert_eq!(found.paths.len(), 3);
    assert_eq!(found.figures.cpcv_paths.trials_total, SWEPT);
}

#[test]
fn a_strategy_that_carries_a_position_has_no_paths_and_keeps_its_pbo() {
    let mut scope = scope();
    scope.carries_positions = true;
    let found = figures(&scope);
    let reason = Some(Unknown::CarriesPositions);
    assert_eq!(found.figures.cpcv_paths.unknown, reason);
    assert!(found.paths.is_empty());
    assert!(found.figures.pbo.value.is_some());
}

#[test]
fn a_strategy_that_carries_a_position_says_so_and_its_pbo_keeps_its_number() {
    let intraday = figures(&scope()).figures;
    let mut held = scope();
    held.carries_positions = true;
    let found = figures(&held).figures;
    assert_eq!(found.pbo, intraday.pbo);
    let written = serde_json::to_value(&found).expect("JSON");
    assert_eq!(written["carries_positions"], true);
}

#[test]
fn an_intraday_strategy_says_it_carries_none() {
    let written = serde_json::to_value(figures(&scope()).figures).expect("JSON");
    assert_eq!(written["carries_positions"], false);
}

#[test]
fn paths_rest_on_every_trial_of_the_sweep() {
    let mut scope = scope();
    scope.trials[2].series = None;
    let found = figures(&scope);
    assert_eq!(
        found.figures.cpcv_paths.unknown,
        Some(Unknown::TrialLeftOut)
    );
    assert_eq!(found.figures.cpcv_paths.trials_left_out, 1);
}

#[test]
fn a_stopped_job_stops_its_combinations() {
    let scope = scope();
    scope.stop.store(true, Ordering::Relaxed);
    let found = figures(&scope);
    assert_eq!(found.figures.pbo.unknown, Some(Unknown::Stopped));
    assert!(found.selections.is_empty());
}

#[test]
fn a_job_stopped_after_its_combinations_stops_its_paths() {
    let mut scope = scope();
    scope.groups = 4;
    let (frame, _) = Frame::of(&scope);
    let split = frame.cscv();
    assert!(split.is_ok());
    assert!(frame.paths(&split).is_ok());
    scope.stop.store(true, Ordering::Relaxed);
    assert_eq!(frame.paths(&split).err(), Some(Unknown::Stopped));
}

#[test]
fn a_count_below_the_series_held_gives_way_to_them() {
    let mut scope = scope();
    scope.family_trials = 5;
    let found = figures(&scope).figures;
    assert_eq!(found.family_trials, 12);
    assert_eq!(found.family_left_out, 0);
    let figure = found.deflated_sharpe.value.expect("known");
    assert_eq!(figure.trials, 12);
    let correlation = figure.average_correlation.expect("known");
    let wanted = correlation + (1.0 - correlation) * 12.0;
    assert!((figure.effective_trials - wanted).abs() < 1e-9);
    assert_eq!(found.deflated_sharpe.trials_total, 12);
}

#[test]
fn the_best_cell_unknown_leaves_every_figure_that_needs_it_unknown_with_its_count() {
    let mut scope = scope();
    scope.trials[1].series = None;
    let found = figures(&scope).figures;
    assert_eq!(found.best, None);
    assert_eq!((found.trials_total, found.trials_left_out), (SWEPT, 1));
    assert_eq!((found.family_trials, found.family_left_out), (12, 1));
    let reason = Some(Unknown::TrialLeftOut);
    assert_eq!(found.deflated_sharpe.unknown, reason);
    assert_eq!(found.deflated_sharpe.value, None);
    assert_eq!(found.pbo.unknown, reason);
    assert_eq!(
        (found.pbo.trials_total, found.pbo.trials_left_out),
        (SWEPT, 1)
    );
    assert_eq!(found.degradation.unknown, reason);
    assert_eq!(found.out_of_sample_loss.unknown, reason);
    assert_eq!(found.plateau.unknown, reason);
    assert_eq!(found.t_hurdle.unknown, reason);
}

#[test]
fn an_unknown_trial_outside_the_sweep_touches_only_the_family_s_figures() {
    let mut scope = scope();
    scope.others[0] = None;
    let found = figures(&scope).figures;
    assert_eq!(found.deflated_sharpe.unknown, Some(Unknown::TrialLeftOut));
    assert_eq!(found.family_left_out, 1);
    assert_eq!(found.trials_left_out, 0);
    assert!(found.pbo.value.is_some());
    assert!(found.plateau.value.is_some());
    assert!(found.t_hurdle.value.is_some());
}

#[test]
fn a_trial_with_no_objective_leaves_the_best_and_what_rests_on_it_unknown() {
    let mut scope = scope();
    scope.trials[3].objective = None;
    let found = figures(&scope).figures;
    assert_eq!(found.best, None);
    let reason = Some(Unknown::ObjectiveUnknown);
    assert_eq!(found.deflated_sharpe.unknown, reason);
    assert_eq!(found.haircut.unknown, reason);
    assert_eq!(found.t_hurdle.unknown, reason);
    assert_eq!(found.plateau.unknown, reason);
    assert!(found.pbo.value.is_some());
    assert!(found.adjusted_p_values.value.is_some());
}

#[test]
fn a_day_one_trial_lacks_is_left_out_of_all_of_them_and_counted() {
    let mut scope = scope();
    let days = scope.trials[0].series.as_mut().expect("known");
    days.remove(10);
    let found = figures(&scope).figures;
    assert_eq!(found.sessions, dates().len() - 1);
    assert_eq!(found.sessions_left_out, 1);
    assert!(found.deflated_sharpe.value.is_some());
}
