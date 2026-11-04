use super::super::fixture::{assert_near, dates, numbers, parsed, series};
use super::super::report::{Unknown, ValidationReport};
use super::*;
use crate::metrics::stats::inference::newey_west_t;
use crate::metrics::support::{net_day, traded, view_day};
use crate::results::daily::DayStatus;
use serde_json::{Value, json};
use time::macros::date;

pub(super) const DEFLATED: &str = include_str!("../../../fixtures/validation/deflated.json");
pub(super) const ADJUSTED: &str = include_str!("../../../fixtures/validation/figures.json");
pub(super) const CSCV: &str = include_str!("../../../fixtures/validation/cscv.json");
pub(super) const TOLERANCE: f64 = 1e-9;
pub(super) const SWEPT: usize = 8;
const GROUPS: usize = 16;

pub(super) fn dated(row: &[f64]) -> Series {
    let days = dates().into_iter().zip(row);
    Some(days.map(|(day, net)| (day, *net as i64)).collect())
}

fn trial(at: usize, row: &[f64], objective: f64) -> ScopeTrial {
    ScopeTrial {
        trial_index: at as i32,
        series: dated(row),
        objective: Some(objective),
        coordinates: Some(vec![at / 4, at % 4]),
    }
}

fn sharpes() -> Vec<f64> {
    numbers(&parsed(DEFLATED)["sharpes"])
}

pub(super) fn scope_of(rows: &[Vec<f64>], swept: usize) -> Scope {
    let scores = sharpes();
    let own = rows[..swept].iter().enumerate();
    Scope {
        window: None,
        trials: own.map(|(at, row)| trial(at, row, scores[at])).collect(),
        others: rows[swept..].iter().map(|row| dated(row)).collect(),
        family_trials: rows.len(),
        direction: Direction::Maximise,
        groups: GROUPS,
        steps: vec![3, 4],
        carries_positions: false,
        stop: Arc::default(),
    }
}

pub(super) fn scope() -> Scope {
    scope_of(&series(), SWEPT)
}

pub(super) fn number(values: &Value, name: &str) -> f64 {
    values[name].as_f64().expect("a number")
}

#[test]
fn a_family_of_twelve_deflates_by_all_twelve_though_the_sweep_ran_eight() {
    let found = figures(&scope()).figures;
    let expected = parsed(DEFLATED);
    let wanted = &expected["families"][0];
    let figure = found.deflated_sharpe.value.expect("known");
    assert_eq!(found.deflated_sharpe.trials_total, 12);
    assert_eq!(found.trials_total, SWEPT);
    assert_eq!(figure.trials, 12);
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
    let variance = number(&expected, "variance");
    assert_near(figure.sharpe_variance, variance, TOLERANCE, "variance");
    let correlation = number(&expected, "average_correlation");
    assert_near(
        figure.average_correlation.expect("known"),
        correlation,
        TOLERANCE,
        "correlation",
    );
    assert_eq!(figure.threshold, 0.95);
    let length = found.backtest_length.value.expect("known");
    let years = number(wanted, "min_backtest_years");
    assert_near(length.years, years, TOLERANCE, "years");
    assert_near(
        length.annual_sharpe,
        number(&expected, "annual_sharpe"),
        TOLERANCE,
        "SR",
    );
}

#[test]
fn the_family_s_count_moves_the_deflated_sharpe_by_k_plus_m_plus_j() {
    let rows = series();
    let (k, m, j) = (6, 4, 2);
    let scope = scope_of(&rows, k);
    assert_eq!(scope.others.len(), m + j);
    let smaller = figures(&scope_of(&rows[..k + m], k)).figures;
    let found = figures(&scope).figures;
    assert_eq!(found.deflated_sharpe.trials_total, k + m + j);
    assert_eq!(smaller.deflated_sharpe.trials_total, k + m);
    let wider = found.deflated_sharpe.value.expect("known");
    let narrower = smaller.deflated_sharpe.value.expect("known");
    assert_eq!(wider.trials, k + m + j);
    assert_eq!(narrower.trials, k + m);
    let correlation = wider.average_correlation.expect("known");
    let wanted = correlation + (1.0 - correlation) * 12.0;
    assert_near(wider.effective_trials, wanted, TOLERANCE, "N");
}

#[test]
fn the_adjusted_p_values_cover_the_sweep_and_adjust_over_the_whole_family() {
    let expected = parsed(ADJUSTED);
    let lift = number(&expected, "lift");
    let raised = |(at, row): (usize, &Vec<f64>)| -> Vec<f64> {
        row.iter().map(|net| net + lift * at as f64).collect()
    };
    let rows: Vec<Vec<f64>> = series().iter().enumerate().map(raised).collect();
    let found = figures(&scope_of(&rows, SWEPT)).figures;
    let listed = found.adjusted_p_values.value.expect("known");
    assert_eq!(listed.len(), SWEPT);
    let column = |name: &str| numbers(&expected[name]);
    let (t, p) = (column("t"), column("p_values"));
    let (holm, hochberg) = (column("holm"), column("benjamini_hochberg"));
    let yekutieli = column("benjamini_yekutieli");
    for (at, one) in listed.iter().enumerate() {
        assert_eq!(one.trial_index, at as i32);
        assert_near(one.t, t[at], TOLERANCE, "t");
        assert_near(one.p_value, p[at], TOLERANCE, "p");
        assert_near(one.holm, holm[at], TOLERANCE, "holm");
        assert_near(one.benjamini_hochberg, hochberg[at], TOLERANCE, "bh");
        assert_near(one.benjamini_yekutieli, yekutieli[at], TOLERANCE, "by");
    }
}

#[test]
fn pbo_runs_over_the_sweep_s_own_trials_and_equals_the_written_out_algorithm() {
    let expected = parsed(CSCV);
    let case = expected["cases"]
        .as_array()
        .expect("the cases")
        .iter()
        .find(|case| case["groups"] == json!(GROUPS))
        .expect("sixteen groups")
        .clone();
    let rows = series();
    let result = figures(&scope_of(&rows, rows.len()));
    let found = result.figures;
    let pbo = found.pbo.value.expect("known");
    assert_near(pbo.pbo, number(&case, "pbo"), TOLERANCE, "pbo");
    assert_eq!(pbo.groups, GROUPS);
    assert_eq!(pbo.combinations, 12_870);
    assert_eq!(pbo.threshold, 0.05);
    assert_eq!(result.selections.len(), 12_870);
    let degraded = found.degradation.value.expect("known");
    assert_near(degraded.slope, number(&case, "slope"), TOLERANCE, "slope");
    let loss = found.out_of_sample_loss.value.expect("known");
    assert_near(loss, number(&case, "loss"), TOLERANCE, "loss");
}

#[test]
fn the_best_trial_is_named_and_its_t_stands_beside_the_hurdle() {
    let expected = parsed(ADJUSTED);
    let found = figures(&scope()).figures;
    let best = found.best.expect("known");
    assert_eq!(best.trial_index, 1);
    let hurdle = found.t_hurdle.value.expect("known");
    assert_eq!(hurdle.hurdle, 3.0);
    let lags = expected["lags"].as_u64().expect("the lags") as usize;
    let wanted = newey_west_t(&series()[1], lags).expect("known");
    assert_near(hurdle.t, wanted, TOLERANCE, "t");
}

#[test]
fn the_plateau_reads_the_cells_around_the_best() {
    let found = figures(&scope()).figures;
    let plateau = found.plateau.value.expect("known");
    assert_eq!(plateau.neighbours, 5);
    assert_eq!(plateau.possible, 5);
}

#[test]
fn a_best_trial_that_lost_has_no_haircut_and_no_backtest_length() {
    let mut scope = scope();
    let scores = sharpes();
    let losing = scores.iter().position(|one| *one < 0.0).expect("a loser");
    for one in &mut scope.trials {
        one.objective = Some(if one.trial_index == losing as i32 {
            1.0
        } else {
            0.0
        });
    }
    let found = figures(&scope).figures;
    assert_eq!(found.haircut.unknown, Some(Unknown::SharpeNotPositive));
    assert_eq!(
        found.backtest_length.unknown,
        Some(Unknown::SharpeNotPositive)
    );
    assert!(found.deflated_sharpe.value.is_some());
}

#[test]
fn a_minimised_objective_chooses_the_lowest() {
    let mut scope = scope();
    scope.direction = Direction::Minimise;
    let scores = sharpes();
    let lowest = (0..SWEPT).min_by(|one, other| scores[*one].total_cmp(&scores[*other]));
    let found = figures(&scope).figures;
    assert_eq!(
        found.best.map(|best| best.trial_index),
        lowest.map(|at| at as i32)
    );
}

#[test]
fn level_scores_go_to_the_lowest_trial_index() {
    let mut scope = scope();
    for one in &mut scope.trials {
        one.objective = Some(1.0);
    }
    let found = figures(&scope).figures;
    assert_eq!(found.best.map(|best| best.trial_index), Some(0));
}

#[test]
fn a_record_under_four_sessions_is_too_short_for_the_moments() {
    let rows: Vec<Vec<f64>> = series().iter().map(|row| row[..3].to_vec()).collect();
    let found = figures(&scope_of(&rows, SWEPT)).figures;
    assert_eq!(found.deflated_sharpe.unknown, Some(Unknown::TooFewSessions));
    assert_eq!(found.t_hurdle.unknown, Some(Unknown::TooFewSessions));
    assert_eq!(found.pbo.unknown, Some(Unknown::GroupsAboveSessions));
    assert!(found.plateau.value.is_some());
}

#[test]
fn more_groups_than_a_job_can_rank_leave_pbo_unknown_and_nothing_else() {
    let mut scope = scope();
    scope.groups = 40;
    let found = figures(&scope).figures;
    assert_eq!(found.pbo.unknown, Some(Unknown::TooManySplits));
    assert!(found.deflated_sharpe.value.is_some());
}

#[test]
fn a_trial_off_the_grid_leaves_the_plateau_unknown() {
    let mut scope = scope();
    scope.trials[0].coordinates = None;
    let found = figures(&scope).figures;
    assert_eq!(found.plateau.unknown, Some(Unknown::OffTheGrid));
}

#[test]
fn a_best_with_no_neighbour_tried_says_so() {
    let mut scope = scope();
    for (at, one) in scope.trials.iter_mut().enumerate() {
        one.coordinates = Some(vec![at * 3, 0]);
    }
    scope.steps = vec![40, 1];
    let found = figures(&scope).figures;
    assert_eq!(found.plateau.unknown, Some(Unknown::NoNeighbours));
}

#[test]
fn a_scope_with_no_trial_is_unknown_throughout() {
    let found = figures(&Scope {
        window: Some(2),
        trials: Vec::new(),
        others: Vec::new(),
        family_trials: 0,
        direction: Direction::Maximise,
        groups: GROUPS,
        steps: Vec::new(),
        carries_positions: false,
        stop: Arc::default(),
    })
    .figures;
    assert_eq!(found.window, Some(2));
    assert_eq!(found.best, None);
    assert_eq!(found.sessions_per_year, None);
    assert_eq!(found.pbo.unknown, Some(Unknown::TooFewTrials));
}

#[test]
fn a_view_s_series_keeps_flat_days_leaves_gaps_out_and_goes_unknown_on_an_unknown_day() {
    let days = vec![
        traded(date!(2026 - 08 - 04), 80_000, 2_000, 300, 3_200),
        traded(date!(2026 - 08 - 03), 50_000, 1_000, 250, 3_000),
        view_day(date!(2026 - 08 - 05), DayStatus::NoTrade, None),
        view_day(date!(2026 - 08 - 06), DayStatus::NoData, None),
    ];
    let known = series_of(&days).expect("known");
    assert_eq!(known.len(), 3);
    assert_eq!(known[0].0, date!(2026 - 08 - 03));
    assert_eq!(known[2], (date!(2026 - 08 - 05), 0));
    let mut unknown = net_day(date!(2026 - 08 - 03), 5_000);
    unknown.day.net_pnl = None;
    assert_eq!(series_of(&[unknown]), None);
}

#[test]
fn the_report_s_keys_are_the_ones_the_dashboard_reads() {
    let report = ValidationReport {
        sharpe_basis: crate::validation::report::SHARPE_OF_PNL,
        objective: "net_pnl".to_string(),
        scopes: vec![figures(&scope()).figures],
    };
    let written = serde_json::to_value(&report).expect("JSON");
    assert_eq!(written["sharpe_basis"], "pnl_no_risk_free_deduction");
    let one = &written["scopes"][0];
    assert_eq!(one["window"], Value::Null);
    assert_eq!(one["family_trials"], 12);
    assert_eq!(one["best"]["trial_index"], 1);
    for key in [
        "adjusted_p_values",
        "deflated_sharpe",
        "backtest_length",
        "haircut",
        "t_hurdle",
        "pbo",
        "degradation",
        "out_of_sample_loss",
        "cpcv_paths",
        "plateau",
    ] {
        let figure = one[key].as_object().expect(key);
        let mut keys: Vec<&str> = figure.keys().map(String::as_str).collect();
        keys.sort_unstable();
        assert_eq!(
            keys,
            ["trials_left_out", "trials_total", "unknown", "value"],
            "{key}"
        );
    }
    let mut left_out = scope();
    left_out.trials[0].series = None;
    let written = serde_json::to_value(figures(&left_out).figures).expect("JSON");
    assert_eq!(written["pbo"]["unknown"], "trial_left_out");
}
