use super::*;
use crate::metrics::days::series;
use crate::metrics::stats::fixture::assert_near;
use crate::metrics::support::traded;
use crate::metrics::value::{Needs, Value};
use crate::results::view::ViewDay;
use time::macros::date;

const YEAR: f64 = 252.0;

fn days() -> Vec<ViewDay> {
    [200, -100, 300, 0, -200]
        .into_iter()
        .enumerate()
        .map(|(place, net)| {
            traded(
                date!(2026 - 08 - 03) + time::Duration::days(place as i64),
                net,
                0,
                0,
                0,
            )
        })
        .collect()
}

fn row(id: i64, effective_from: Date, rate_ppb: i64) -> RateUsed {
    RateUsed {
        id,
        effective_from,
        rate_ppb,
    }
}

fn real(metric: &Metric) -> Option<f64> {
    match metric.value {
        Some(Value::Real(value)) => Some(value),
        Some(Value::Whole(value)) => Some(value as f64),
        None => None,
    }
}

#[test]
fn the_rate_in_force_is_the_latest_row_at_or_before_the_day() {
    let rows = [
        row(2, date!(2026 - 08 - 07), 50_000_000),
        row(1, date!(2026 - 07 - 01), 52_500_000),
    ];
    let found = rates_in_force(
        &[
            date!(2026 - 06 - 30),
            date!(2026 - 08 - 06),
            date!(2026 - 08 - 07),
        ],
        &rows,
    );
    assert_eq!(found, vec![None, Some(0.0525), Some(0.05)]);
}

#[test]
fn sharpe_and_sortino_worked_by_hand_with_nothing_deducted() {
    let found = capital_figures(&series(&days()), Some(10_000), &[], Some(YEAR));
    assert!(!found.rate_deducted);
    let expected = 0.004 / 0.00043f64.sqrt() * YEAR.sqrt();
    assert_near(real(&found.sharpe), expected, 1e-11);
    assert_near(real(&found.sortino), 0.4 * YEAR.sqrt(), 1e-11);
    assert_eq!(found.sharpe.n, 5);
    assert_eq!(found.sharpe.needs, None);
}

#[test]
fn sharpe_worked_by_hand_with_a_rate_in_force() {
    let rows = [row(1, date!(2026 - 07 - 01), 25_200_000)];
    let found = capital_figures(&series(&days()), Some(10_000), &rows, Some(YEAR));
    assert!(found.rate_deducted);
    let expected = 0.0039 / 0.00043f64.sqrt() * YEAR.sqrt();
    assert_near(real(&found.sharpe), expected, 1e-11);
}

#[test]
fn one_day_with_no_rate_deducts_nothing_on_any_day() {
    let rows = [row(1, date!(2026 - 08 - 05), 25_200_000)];
    let found = capital_figures(&series(&days()), Some(10_000), &rows, Some(YEAR));
    assert!(!found.rate_deducted);
    let expected = 0.004 / 0.00043f64.sqrt() * YEAR.sqrt();
    assert_near(real(&found.sharpe), expected, 1e-11);
}

#[test]
fn the_ulcer_index_is_percent_of_the_capital() {
    let found = capital_figures(&series(&days()), Some(10_000), &[], Some(YEAR));
    let squares: f64 = [0.0, 1.0, 0.0, 0.0, 2.0].iter().map(|x: &f64| x * x).sum();
    assert_near(real(&found.ulcer_index), (squares / 5.0).sqrt(), 1e-11);
    assert_eq!(found.ulcer_index.unit, Unit::Number);
}

#[test]
fn every_figure_on_capital_says_it_needs_one() {
    let found = capital_figures(&series(&days()), None, &[], Some(YEAR));
    for metric in [
        &found.sharpe,
        &found.sharpe_lo,
        &found.sortino,
        &found.ulcer_index,
        &found.ulcer_performance,
        &found.sharpe_se_lo,
        &found.sharpe_se_mo,
        &found.psr_0,
        &found.min_trl,
    ] {
        assert_eq!(metric.value, None);
        assert_eq!(metric.needs, Some(Needs::Capital));
        assert_eq!(metric.n, 5);
    }
}

#[test]
fn an_unknown_day_is_unknown_and_needs_no_capital_to_say_so() {
    let mut days = days();
    days[1].day.net_pnl = None;
    let found = capital_figures(&series(&days), Some(10_000), &[], Some(YEAR));
    assert_eq!(found.sharpe.value, None);
    assert_eq!(found.sharpe.needs, None);
}

#[test]
fn the_units_are_the_tables() {
    let found = capital_figures(&series(&days()), Some(10_000), &[], Some(YEAR));
    assert_eq!(found.psr_0.unit, Unit::Ratio);
    assert_eq!(found.min_trl.unit, Unit::Days);
    assert_eq!(found.sharpe_se_mo.unit, Unit::Number);
}
