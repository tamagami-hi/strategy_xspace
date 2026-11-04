use super::distribution::normal_quantile;
use super::moments::{excess_kurtosis, floats, mean, sample_sd, skew};

const UPPER_TAIL: f64 = 0.95;
const LOWER_TAIL: f64 = 0.05;

pub fn quantile(sorted: &[f64], share: f64) -> Option<f64> {
    if sorted.is_empty() || !(0.0..=1.0).contains(&share) {
        return None;
    }
    let place = (sorted.len() - 1) as f64 * share;
    let below = place.floor() as usize;
    let above = place.ceil() as usize;
    let weight = place - below as f64;
    Some(sorted[below] + (sorted[above] - sorted[below]) * weight)
}

pub fn historical_var(pnl: &[i64], tail: f64) -> Option<f64> {
    tail_cut(&sorted_floats(pnl), tail).map(|cut| -cut)
}

pub fn expected_shortfall(pnl: &[i64], tail: f64) -> Option<f64> {
    let sorted = sorted_floats(pnl);
    let cut = tail_cut(&sorted, tail)?;
    let worst: Vec<f64> = sorted.into_iter().filter(|day| *day <= cut).collect();
    mean(&worst).map(|average| -average)
}

pub fn cornish_fisher_var(pnl: &[i64], tail: f64) -> Option<f64> {
    let values = floats(pnl);
    let (shape, excess) = (skew(&values)?, excess_kurtosis(&values)?);
    let z = normal_quantile(tail)?;
    let adjusted = z + (z * z - 1.0) * shape / 6.0 + (z.powi(3) - 3.0 * z) * excess / 24.0
        - (2.0 * z.powi(3) - 5.0 * z) * shape * shape / 36.0;
    Some(-(mean(&values)? + sample_sd(&values)? * adjusted))
}

pub fn tail_ratio(pnl: &[i64]) -> Option<f64> {
    let sorted = sorted_floats(pnl);
    if sorted.len() < 2 {
        return None;
    }
    let lower = quantile(&sorted, LOWER_TAIL)?.abs();
    (lower > 0.0).then_some(quantile(&sorted, UPPER_TAIL)?.abs() / lower)
}

pub fn jarque_bera_p(values: &[f64]) -> Option<f64> {
    let (shape, excess) = (skew(values)?, excess_kurtosis(values)?);
    let statistic = values.len() as f64 / 6.0 * (shape * shape + excess * excess / 4.0);
    Some((-statistic / 2.0).exp())
}

fn tail_cut(sorted: &[f64], tail: f64) -> Option<f64> {
    (sorted.len() >= 2 && tail > 0.0 && tail < 1.0)
        .then(|| quantile(sorted, tail))
        .flatten()
}

fn sorted_floats(pnl: &[i64]) -> Vec<f64> {
    let mut sorted = pnl.to_vec();
    sorted.sort_unstable();
    floats(&sorted)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/stats/tail.rs"]
mod tests;
