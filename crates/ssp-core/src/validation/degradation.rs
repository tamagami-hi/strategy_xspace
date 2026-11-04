use super::cscv::Selection;
use crate::metrics::stats::moments::mean;
use crate::metrics::stats::relation::beta;
use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Degradation {
    pub slope: f64,
    pub intercept: f64,
    pub in_sample_mean: f64,
    pub out_of_sample_mean: f64,
}

pub fn degradation(selections: &[Selection]) -> Option<Degradation> {
    let inside: Vec<f64> = selections.iter().map(|one| one.in_sample).collect();
    let outside: Vec<f64> = selections.iter().map(|one| one.out_of_sample).collect();
    let slope = beta(&outside, &inside)?;
    let (in_sample_mean, out_of_sample_mean) = (mean(&inside)?, mean(&outside)?);
    Some(Degradation {
        slope,
        intercept: out_of_sample_mean - slope * in_sample_mean,
        in_sample_mean,
        out_of_sample_mean,
    })
}

pub fn loss_probability(selections: &[Selection]) -> Option<f64> {
    let losses = selections.iter().filter(|one| one.out_of_sample < 0.0);
    (!selections.is_empty()).then(|| losses.count() as f64 / selections.len() as f64)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/validation/degradation.rs"]
mod tests;
