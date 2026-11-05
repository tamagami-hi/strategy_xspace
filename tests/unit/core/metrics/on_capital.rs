use super::*;
use crate::metrics::days::series;
use crate::metrics::stats::fixture::assert_near;
use crate::metrics::support::traded;
use crate::metrics::value::{Needs, Unit, Value};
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
    let found = capital_figures(&series(&days()), Some(10_000), &[], Some(YEAR), None);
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
    let found = capital_figures(&series(&days()), Some(10_000), &rows, Some(YEAR), None);
    assert!(found.rate_deducted);
    let expected = 0.0039 / 0.00043f64.sqrt() * YEAR.sqrt();
    assert_near(real(&found.sharpe), expected, 1e-11);
}

#[test]
fn one_day_with_no_rate_deducts_nothing_on_any_day() {
    let rows = [row(1, date!(2026 - 08 - 05), 25_200_000)];
    let found = capital_figures(&series(&days()), Some(10_000), &rows, Some(YEAR), None);
    assert!(!found.rate_deducted);
    let expected = 0.004 / 0.00043f64.sqrt() * YEAR.sqrt();
    assert_near(real(&found.sharpe), expected, 1e-11);
}

#[test]
fn the_ulcer_index_is_percent_of_the_capital() {
    let found = capital_figures(&series(&days()), Some(10_000), &[], Some(YEAR), None);
    let squares: f64 = [0.0, 1.0, 0.0, 0.0, 2.0].iter().map(|x: &f64| x * x).sum();
    assert_near(real(&found.ulcer_index), (squares / 5.0).sqrt(), 1e-11);
    assert_eq!(found.ulcer_index.unit, Unit::Number);
}

const WORKED_YEAR: f64 = 256.0;
const WORKED_SHARPE: f64 = 16.0 / 3.0;

fn skewed() -> Vec<ViewDay> {
    [20, 20, 20, 20, 20, 20, 20, 20, -70]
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

fn on_skewed(benchmark: Option<f64>) -> CapitalFigures {
    capital_figures(
        &series(&skewed()),
        Some(10_000),
        &[],
        Some(WORKED_YEAR),
        benchmark,
    )
}

#[test]
fn the_benchmark_figure_is_the_reference_formula_worked_by_hand_on_a_negative_skew() {
    let daily = 1.0 / 3.0;
    let skew = -56_000.0 / 800f64.powf(1.5);
    let kurtosis = 4_560_000.0 / 800f64.powi(2);
    let spread = 1.0 - skew * daily + (kurtosis - 1.0) / 4.0 * daily * daily;
    assert_near(Some(skew), -2.474_873_734_152_916, 1e-12);
    assert_near(Some(kurtosis), 7.125, 1e-12);
    assert_near(Some(spread), 1.995_096_800_273_194, 1e-12);
    for (benchmark, expected) in [
        (1.6, 0.679_835_825_183_161_2),
        (8.0, 0.369_286_867_841_256_36),
        (-1.6, 0.807_229_190_082_217),
    ] {
        let found = on_skewed(Some(benchmark));
        assert_near(real(&found.psr_benchmark), expected, 1e-9);
        assert_eq!(found.psr_benchmark.unit, Unit::Ratio);
        assert_eq!(found.psr_benchmark.n, 9);
        assert_eq!(found.psr_benchmark.needs, None);
    }
}

#[test]
fn a_benchmark_equal_to_the_run_s_own_sharpe_reads_one_half() {
    let own = real(&on_skewed(None).sharpe).unwrap();
    assert_near(Some(own), WORKED_SHARPE, 1e-11);
    assert_near(real(&on_skewed(Some(own)).psr_benchmark), 0.5, 1e-12);
    let rows = [row(1, date!(2026 - 07 - 01), 50_000_000)];
    let rated = |benchmark| {
        capital_figures(
            &series(&skewed()),
            Some(10_000),
            &rows,
            Some(WORKED_YEAR),
            benchmark,
        )
    };
    let own = real(&rated(None).sharpe).unwrap();
    assert!(own < WORKED_SHARPE, "{own}");
    assert_near(real(&rated(Some(own)).psr_benchmark), 0.5, 1e-12);
}

#[test]
fn a_benchmark_of_zero_is_psr_0_and_nothing_else_moves() {
    let plain = on_skewed(None);
    let zero = on_skewed(Some(0.0));
    assert_near(real(&zero.psr_0), 0.747_768_924_940_015_2, 1e-9);
    assert_eq!(zero.psr_benchmark.value, zero.psr_0.value);
    let without = CapitalFigures {
        psr_benchmark: plain.psr_benchmark.clone(),
        ..zero
    };
    assert_eq!(without, plain);
}

#[test]
fn the_benchmark_is_annualised_as_sharpe_is_on_the_view_s_own_year() {
    let quarter = capital_figures(
        &series(&skewed()),
        Some(10_000),
        &[],
        Some(WORKED_YEAR / 4.0),
        Some(0.8),
    );
    assert_near(real(&quarter.psr_benchmark), 0.679_835_825_183_161_2, 1e-9);
}

#[test]
fn with_no_benchmark_the_figure_says_it_needs_one() {
    let found = on_skewed(None).psr_benchmark;
    assert_eq!(found, Metric::needs_benchmark(9, Unit::Ratio));
    assert_eq!(found.value, None);
    let shown = serde_json::to_value(&found).unwrap();
    assert_eq!(shown["needs"], "benchmark");
    assert_eq!(shown["value"], serde_json::Value::Null);
}

#[test]
fn a_run_with_no_capital_needs_its_benchmark_first_and_then_its_capital() {
    let bare = |benchmark| {
        capital_figures(&series(&skewed()), None, &[], Some(WORKED_YEAR), benchmark).psr_benchmark
    };
    assert_eq!(bare(None), Metric::needs_benchmark(9, Unit::Ratio));
    assert_eq!(bare(Some(1.6)), Metric::needs_capital(9, Unit::Ratio));
}

#[test]
fn an_unknown_day_or_no_year_leaves_a_set_benchmark_unknown_and_never_zero() {
    let mut days = skewed();
    days[3].day.net_pnl = None;
    let gapped = capital_figures(
        &series(&days),
        Some(10_000),
        &[],
        Some(WORKED_YEAR),
        Some(1.6),
    );
    let yearless = capital_figures(&series(&skewed()), Some(10_000), &[], None, Some(1.6));
    for found in [gapped.psr_benchmark, yearless.psr_benchmark] {
        assert_eq!(found.value, None);
        assert_eq!(found.needs, None);
    }
}

#[test]
fn every_figure_on_capital_says_it_needs_one() {
    let found = capital_figures(&series(&days()), None, &[], Some(YEAR), None);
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
    let found = capital_figures(&series(&days), Some(10_000), &[], Some(YEAR), None);
    assert_eq!(found.sharpe.value, None);
    assert_eq!(found.sharpe.needs, None);
}

#[test]
fn the_units_are_the_tables() {
    let found = capital_figures(&series(&days()), Some(10_000), &[], Some(YEAR), None);
    assert_eq!(found.psr_0.unit, Unit::Ratio);
    assert_eq!(found.min_trl.unit, Unit::Days);
    assert_eq!(found.sharpe_se_mo.unit, Unit::Number);
}
