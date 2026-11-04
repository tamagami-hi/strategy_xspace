use super::super::fixture::{assert_near, dates, numbers, parsed, series};
use super::super::report::Unknown;
use super::tests::{ADJUSTED, CSCV, DEFLATED, TOLERANCE, dated, number, scope, scope_of};
use super::*;
use crate::metrics::stats::distribution::normal_cdf;
use crate::validation::haircut::Haircut;
use serde_json::{Value, json};

const FLAT_GROUPS: usize = 4;

fn with_two_flat(rows: Vec<Vec<f64>>) -> Vec<Vec<f64>> {
    let flat = vec![0.0; dates().len()];
    rows.into_iter().chain([flat.clone(), flat]).collect()
}

fn lifted() -> Vec<Vec<f64>> {
    let lift = number(&parsed(ADJUSTED), "lift");
    let raised = |(at, row): (usize, &Vec<f64>)| -> Vec<f64> {
        row.iter().map(|net| net + lift * at as f64).collect()
    };
    series().iter().enumerate().map(raised).collect()
}

fn assert_held(found: &Haircut, wanted: &Value, name: &str) {
    assert_near(found.p_value, number(wanted, "p_value"), TOLERANCE, name);
    assert_near(found.sharpe, number(wanted, "sharpe"), TOLERANCE, name);
    assert_near(found.haircut, number(wanted, "haircut"), TOLERANCE, name);
}

#[test]
fn two_flat_trials_stay_in_n_and_the_variance_and_out_of_the_correlation() {
    let rows = with_two_flat(series());
    let scope = scope_of(&rows, 12);
    let found = figures(&scope).figures;
    let expected = parsed(DEFLATED);
    let wanted = &expected["flat_family"];
    assert_eq!(found.flat_trials, 2);
    assert_eq!(found.family_trials, 14);
    assert_eq!(found.family_left_out, 0);
    let figure = found.deflated_sharpe.value.expect("known");
    assert_eq!(figure.trials, 14);
    let correlation = figure.average_correlation.expect("known");
    let alone = number(&expected, "average_correlation");
    assert_near(correlation, alone, TOLERANCE, "correlation");
    assert_near(
        figure.sharpe_variance,
        number(wanted, "variance"),
        TOLERANCE,
        "V",
    );
    assert_near(
        figure.effective_trials,
        number(wanted, "effective"),
        TOLERANCE,
        "N",
    );
    assert_near(
        figure.benchmark,
        number(wanted, "benchmark"),
        TOLERANCE,
        "SR0",
    );
    assert_near(
        figure.probability,
        number(wanted, "deflated"),
        TOLERANCE,
        "dsr",
    );
    let years = found.backtest_length.value.expect("known").years;
    assert_near(
        years,
        number(wanted, "min_backtest_years"),
        TOLERANCE,
        "years",
    );
}

#[test]
fn two_flat_trials_read_t_zero_and_p_half_and_adjust_with_the_rest() {
    let rows = with_two_flat(lifted());
    let found = figures(&scope_of(&rows, 12)).figures;
    let expected = parsed(ADJUSTED);
    let wanted = &expected["flat"];
    let listed = found.adjusted_p_values.value.expect("known");
    let column = |name: &str| numbers(&wanted[name]);
    let (t, p) = (column("t"), column("p_values"));
    let (holm, hochberg) = (column("holm"), column("benjamini_hochberg"));
    let yekutieli = column("benjamini_yekutieli");
    for (at, one) in listed.iter().enumerate() {
        assert_near(one.t, t[at], TOLERANCE, "t");
        assert_near(one.p_value, p[at], TOLERANCE, "p");
        assert_near(one.holm, holm[at], TOLERANCE, "holm");
        assert_near(one.benjamini_hochberg, hochberg[at], TOLERANCE, "bh");
        assert_near(one.benjamini_yekutieli, yekutieli[at], TOLERANCE, "by");
    }
    assert_eq!((t[12], p[12]), (0.0, 0.5));
}

#[test]
fn a_flat_trial_in_the_family_keeps_the_haircut_known_and_adjusts_it() {
    let rows = with_two_flat(lifted());
    let mut scope = scope_of(&rows, 12);
    let expected = parsed(ADJUSTED);
    let wanted = &expected["flat"]["haircut"];
    let best = wanted["best"].as_u64().expect("the best") as usize;
    for (at, one) in scope.trials.iter_mut().enumerate() {
        one.objective = Some(if at == best { 1.0 } else { 0.0 });
    }
    let found = figures(&scope).figures.haircut.value.expect("known");
    assert_held(&found.bonferroni, &wanted["bonferroni"], "bonferroni");
    assert_held(&found.holm, &wanted["holm"], "holm");
    assert_held(&found.bhy, &wanted["bhy"], "bhy");
}

#[test]
fn a_loser_eases_neither_the_haircut_nor_the_adjusted_p_values() {
    let winners = lifted();
    let mirrored: Vec<Vec<f64>> = winners[6..]
        .iter()
        .map(|row| row.iter().map(|net| -net).collect())
        .collect();
    let mut with_losers = winners.clone();
    with_losers.extend(mirrored);
    let (bare, full) = (scope_of(&winners, 12), scope_of(&with_losers, 12));
    let (bare, full) = (figures(&bare).figures, figures(&full).figures);
    let best = full.best.expect("known").trial_index as usize;
    let (fewer, more) = (
        bare.haircut.value.expect("known"),
        full.haircut.value.expect("known"),
    );
    assert!(more.holm.p_value >= fewer.holm.p_value);
    assert!(more.bhy.p_value >= fewer.bhy.p_value);
    let fewer = bare.adjusted_p_values.value.expect("known");
    let more = full.adjusted_p_values.value.expect("known");
    assert!(more[best].holm >= fewer[best].holm);
    assert!(more[best].benjamini_yekutieli >= fewer[best].benjamini_yekutieli);
}

#[test]
fn a_flat_trial_and_flat_halves_in_the_sweep_read_zero_in_pbo() {
    let figures_expected = parsed(CSCV);
    let mut rows = series();
    for one in figures_expected["zeroed"].as_array().expect("the zeroed") {
        let place = |name: &str| one[name].as_u64().expect("a place") as usize;
        rows[place("trial")][place("from")..place("to")].fill(0.0);
    }
    let mut scope = scope_of(&rows, rows.len());
    scope.groups = FLAT_GROUPS;
    let result = figures(&scope);
    let case = figures_expected["flat"].as_array().expect("the cases");
    let case = case
        .iter()
        .find(|case| case["groups"] == json!(FLAT_GROUPS));
    let case = case.expect("four groups");
    let pbo = result.figures.pbo.value.expect("known");
    assert_near(pbo.pbo, number(case, "pbo"), TOLERANCE, "pbo");
    assert_eq!(result.figures.flat_trials, 1);
    assert!(result.selections.iter().any(|one| one.out_of_sample == 0.0));
}

#[test]
fn a_flat_trial_may_be_the_best_and_reads_a_sharpe_of_zero() {
    let rows = with_two_flat(series());
    let mut scope = scope_of(&rows, 12);
    scope.trials.push(ScopeTrial {
        trial_index: 12,
        series: scope.others[0].clone(),
        objective: Some(9.0),
        coordinates: Some(vec![3, 0]),
    });
    scope.others.remove(0);
    scope.steps = vec![4, 4];
    let found = figures(&scope).figures;
    assert_eq!(found.best.map(|best| best.trial_index), Some(12));
    let figure = found.deflated_sharpe.value.expect("known");
    assert_eq!(figure.sharpe, 0.0);
    assert_eq!((figure.skew, figure.kurtosis), (None, None));
    let root = ((dates().len() - 1) as f64).sqrt();
    let wanted = normal_cdf(-figure.benchmark * root);
    assert_near(figure.probability, wanted, TOLERANCE, "dsr");
    assert_eq!(found.t_hurdle.value.expect("known").t, 0.0);
    assert_eq!(found.haircut.unknown, Some(Unknown::SharpeNotPositive));
    assert_eq!(
        found.backtest_length.unknown,
        Some(Unknown::SharpeNotPositive)
    );
}

#[test]
fn a_family_of_flat_trials_shrinks_nothing_and_reads_a_probability_of_a_half() {
    let flat = vec![0.0; dates().len()];
    let rows = vec![flat.clone(), flat.clone(), flat];
    let mut scope = scope_of(&rows, 3);
    for one in &mut scope.trials {
        one.objective = Some(0.0);
    }
    let found = figures(&scope).figures;
    assert_eq!(found.flat_trials, 3);
    let figure = found.deflated_sharpe.value.expect("known");
    assert_eq!(figure.average_correlation, None);
    assert_eq!(figure.effective_trials, 3.0);
    assert_near(figure.probability, 0.5, TOLERANCE, "dsr");
}

#[test]
fn a_flat_trial_with_no_objective_is_not_scored_and_blocks_nothing() {
    let mut rows = series();
    let flat = vec![0.0; dates().len()];
    rows[0] = flat;
    let mut scope = scope_of(&rows, 8);
    scope.trials[0].objective = None;
    let found = figures(&scope).figures;
    assert_eq!(found.best.map(|best| best.trial_index), Some(1));
    assert!(found.deflated_sharpe.value.is_some());
    let plateau = found.plateau.value.expect("known");
    assert_eq!((plateau.neighbours, plateau.possible), (4, 5));
}

#[test]
fn every_trial_flat_with_no_objective_leaves_the_best_unknown() {
    let flat = vec![0.0; dates().len()];
    let rows = vec![flat.clone(), flat];
    let mut scope = scope_of(&rows, 2);
    for one in &mut scope.trials {
        one.objective = None;
    }
    let found = figures(&scope).figures;
    assert_eq!(found.best, None);
    assert_eq!(
        found.deflated_sharpe.unknown,
        Some(Unknown::ObjectiveUnknown)
    );
}

#[test]
fn a_trial_with_an_unknown_day_stays_left_out_beside_a_flat_one() {
    let rows = with_two_flat(series());
    let mut scope = scope_of(&rows, 12);
    scope.trials[4].series = None;
    let found = figures(&scope).figures;
    assert_eq!(found.flat_trials, 2);
    assert_eq!(found.deflated_sharpe.unknown, Some(Unknown::TrialLeftOut));
    assert_eq!(found.adjusted_p_values.unknown, Some(Unknown::TrialLeftOut));
    assert_eq!(found.pbo.unknown, Some(Unknown::TrialLeftOut));
}

#[test]
fn one_amount_other_than_zero_every_session_has_no_sharpe_ratio() {
    let mut scope = scope();
    let level = vec![500.0; dates().len()];
    scope.trials[5].series = dated(&level);
    let found = figures(&scope).figures;
    assert_eq!(found.flat_trials, 0);
    let reason = Some(Unknown::ConstantSeries);
    assert_eq!(found.deflated_sharpe.unknown, reason);
    assert_eq!(found.adjusted_p_values.unknown, reason);
    assert_eq!(found.pbo.unknown, reason);
}
