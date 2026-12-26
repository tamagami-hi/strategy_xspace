use crate::whatif::cloud::{Columns, Edges};

pub const FIRST: usize = 10;
pub const SCORED_FROM: usize = 15;
const WIDE_FROM: usize = 5;
const HALF_AFTER: f64 = 30.0;
const FALLS_BY: f64 = 2.0;
const NEAR: u8 = 55;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotRanked {
    TooEarly,
    NoIndex,
}

impl NotRanked {
    pub fn name(self) -> &'static str {
        match self {
            Self::TooEarly => "too_early",
            Self::NoIndex => "no_index",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ranked {
    pub until: usize,
    pub away: Vec<f64>,
    pub first: Vec<usize>,
}

pub fn score(away: f64) -> u8 {
    match away.is_nan() {
        true => 1,
        false => (100.0 * (-FALLS_BY * away).exp()).round().max(1.0) as u8,
    }
}

impl Ranked {
    pub fn one_is_near(&self) -> bool {
        let nearest = self.first.first();
        nearest.is_some_and(|path| score(self.away[*path]) > NEAR)
    }
}

pub fn ranked(
    kept: &Columns<'_>,
    edges: &Edges,
    came: &[Option<f64>],
) -> Result<Ranked, NotRanked> {
    let until = came.len().saturating_sub(1).min(kept.minutes() - 1);
    if until < SCORED_FROM {
        return Err(NotRanked::TooEarly);
    }
    let half = |minute: usize| f64::from(edges.upper[minute] - edges.lower[minute]) / 2.0;
    let least = half(WIDE_FROM);
    let (mut away, mut weights) = (vec![0.0; kept.paths()], 0.0);
    for (minute, real) in came.iter().enumerate().take(until + 1).skip(1) {
        let Some(real) = real else {
            continue;
        };
        let weight = 0.5_f64.powf((until - minute) as f64 / HALF_AFTER);
        weights += weight;
        let half = half(minute).max(least);
        for (away, value) in away.iter_mut().zip(kept.at(minute)) {
            *away += weight * ((f64::from(*value) - real) / half).powi(2);
        }
    }
    if weights == 0.0 {
        return Err(NotRanked::NoIndex);
    }
    for away in &mut away {
        *away = (*away / weights).sqrt();
    }
    let nan_last = |path: &usize| match away[*path] {
        away if away.is_nan() => f64::INFINITY,
        away => away,
    };
    let mut first: Vec<usize> = (0..away.len()).collect();
    first.sort_by(|a, b| nan_last(a).total_cmp(&nan_last(b)));
    first.truncate(FIRST);
    Ok(Ranked { until, away, first })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/ranked.rs"]
mod tests;
