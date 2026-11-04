use crate::metrics::stats::distribution::normal_quantile;
use crate::metrics::stats::inference::SharpeSample;
use crate::metrics::stats::moments::{mean, sample_sd};
use serde::Serialize;
use std::f64::consts::E;

pub const DSR_THRESHOLD: f64 = 0.95;
const EULER_GAMMA: f64 = 0.577_215_664_901_532_9;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Deflated {
    pub benchmark: f64,
    pub probability: f64,
}

pub fn expected_max(trials: f64) -> Option<f64> {
    let near = normal_quantile(1.0 - 1.0 / trials)?;
    let far = normal_quantile(1.0 - 1.0 / (trials * E))?;
    Some((1.0 - EULER_GAMMA) * near + EULER_GAMMA * far)
}

pub fn sharpe_variance(sharpes: &[f64]) -> Option<f64> {
    sample_sd(sharpes).map(|deviation| deviation * deviation)
}

pub fn average_correlation(series: &[Vec<f64>]) -> Option<f64> {
    let days = series.first()?.len();
    if series.len() < 2 {
        return None;
    }
    let mut together = vec![0.0; days];
    for one in series {
        let scaled = unit_length(one)?;
        if scaled.len() != days {
            return None;
        }
        for (total, value) in together.iter_mut().zip(scaled) {
            *total += value;
        }
    }
    let count = series.len() as f64;
    let squares: f64 = together.iter().map(|total| total * total).sum();
    Some((squares - count) / (count * (count - 1.0)))
}

fn unit_length(values: &[f64]) -> Option<Vec<f64>> {
    let centre = mean(values)?;
    let squares: f64 = values.iter().map(|value| (value - centre).powi(2)).sum();
    let length = squares.sqrt();
    (length > 0.0).then(|| {
        let scaled = values.iter().map(|value| (value - centre) / length);
        scaled.collect()
    })
}

pub fn effective_trials(trials: f64, average_correlation: f64) -> f64 {
    average_correlation + (1.0 - average_correlation) * trials
}

pub fn deflated(sample: &SharpeSample, trials: f64, variance: f64) -> Option<Deflated> {
    if !variance.is_finite() || variance < 0.0 {
        return None;
    }
    let benchmark = variance.sqrt() * expected_max(trials)?;
    Some(Deflated {
        benchmark,
        probability: sample.probabilistic(benchmark)?,
    })
}

pub fn min_backtest_years(trials: f64, annual_sharpe: f64) -> Option<f64> {
    if annual_sharpe.is_nan() || annual_sharpe <= 0.0 {
        return None;
    }
    Some((expected_max(trials)? / annual_sharpe).powi(2))
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/validation/deflated.rs"]
mod tests;
