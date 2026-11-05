use super::days::SeriesDay;
use super::stats::annual::excess_returns;
use super::stats::inference::{SharpeSample, newey_west_lags};
use super::stats::ratios::{sharpe, sharpe_lo, sortino, ulcer_index, ulcer_performance};
use super::value::{Metric, Unit};
use crate::results::view::RateUsed;
use time::Date;

pub const MIN_TRL_CONFIDENCE: f64 = 0.95;
const NO_EDGE: f64 = 0.0;
const PPB_OF_ONE: f64 = 1_000_000_000.0;

#[derive(Debug, Clone, PartialEq)]
pub struct CapitalFigures {
    pub sharpe: Metric,
    pub sharpe_lo: Metric,
    pub sortino: Metric,
    pub ulcer_index: Metric,
    pub ulcer_performance: Metric,
    pub sharpe_se_lo: Metric,
    pub sharpe_se_mo: Metric,
    pub psr_0: Metric,
    pub psr_benchmark: Metric,
    pub min_trl: Metric,
    pub rate_deducted: bool,
}

pub fn rates_in_force(days: &[Date], rows: &[RateUsed]) -> Vec<Option<f64>> {
    days.iter()
        .map(|day| {
            rows.iter()
                .filter(|row| row.effective_from <= *day)
                .max_by_key(|row| row.effective_from)
                .map(|row| row.rate_ppb as f64 / PPB_OF_ONE)
        })
        .collect()
}

pub fn capital_figures(
    series: &[SeriesDay],
    capital_paise: Option<i64>,
    risk_free_rates: &[RateUsed],
    sessions_per_year: Option<f64>,
    benchmark_sharpe: Option<f64>,
) -> CapitalFigures {
    let n = series.len();
    let Some(capital) = capital_paise else {
        return needing_capital(n, benchmark_sharpe);
    };
    let known: Option<Vec<i64>> = series.iter().map(|day| day.net_pnl).collect();
    let dates: Vec<Date> = series.iter().map(|day| day.date).collect();
    let rates = rates_in_force(&dates, risk_free_rates);
    let excess = known
        .as_deref()
        .zip(sessions_per_year)
        .and_then(|(net, year)| Some((excess_returns(net, capital, &rates, year)?, year)));
    let rate_deducted = excess.as_ref().is_some_and(|(found, _)| found.deducted);
    let on_excess = |measure: &dyn Fn(&[f64], f64) -> Option<f64>| {
        excess
            .as_ref()
            .and_then(|(found, year)| measure(&found.values, *year))
    };
    let ulcer = known.as_deref().and_then(|net| ulcer_index(net, capital));
    let lags = newey_west_lags(n);
    let sample = excess
        .as_ref()
        .and_then(|(found, _)| SharpeSample::of(&found.values));
    CapitalFigures {
        sharpe: Metric::number(on_excess(&sharpe), n),
        sharpe_lo: Metric::number(on_excess(&|values, year| sharpe_lo(values, year, lags)), n),
        sortino: Metric::number(on_excess(&sortino), n),
        ulcer_index: Metric::number(ulcer, n),
        ulcer_performance: Metric::number(
            ulcer.and_then(|ulcer| {
                on_excess(&|values, year| ulcer_performance(values, year, ulcer))
            }),
            n,
        ),
        sharpe_se_lo: Metric::number(sample.and_then(|found| found.se_lo()), n),
        sharpe_se_mo: Metric::number(sample.and_then(|found| found.se_mertens_opdyke()), n),
        psr_0: Metric::real(
            sample.and_then(|found| found.probabilistic(NO_EDGE)),
            n,
            Unit::Ratio,
        ),
        psr_benchmark: match benchmark_sharpe {
            Some(annual) => Metric::real(
                sample
                    .zip(sessions_per_year)
                    .and_then(|(found, year)| found.probabilistic(annual / year.sqrt())),
                n,
                Unit::Ratio,
            ),
            None => Metric::needs_benchmark(n, Unit::Ratio),
        },
        min_trl: Metric::real(
            sample.and_then(|found| found.min_track_record(NO_EDGE, MIN_TRL_CONFIDENCE)),
            n,
            Unit::Days,
        ),
        rate_deducted,
    }
}

fn needing_capital(n: usize, benchmark_sharpe: Option<f64>) -> CapitalFigures {
    let number = || Metric::needs_capital(n, Unit::Number);
    CapitalFigures {
        sharpe: number(),
        sharpe_lo: number(),
        sortino: number(),
        ulcer_index: number(),
        ulcer_performance: number(),
        sharpe_se_lo: number(),
        sharpe_se_mo: number(),
        psr_0: Metric::needs_capital(n, Unit::Ratio),
        psr_benchmark: match benchmark_sharpe {
            Some(_) => Metric::needs_capital(n, Unit::Ratio),
            None => Metric::needs_benchmark(n, Unit::Ratio),
        },
        min_trl: Metric::needs_capital(n, Unit::Days),
        rate_deducted: false,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/metrics/on_capital.rs"]
mod tests;
