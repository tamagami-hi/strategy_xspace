use crate::metrics::objective::{Direction, counts_trades, direction_of};
use serde_json::Value;
use std::cmp::Ordering;

pub const ZERO_WHEN_NEVER_TRADED: [&str; 2] = ["sharpe", "sharpe_lo"];

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Candidate {
    pub index: i64,
    pub score: Option<f64>,
    pub by_positions: bool,
}

impl Candidate {
    pub fn of(index: i64, metrics: Option<&Value>, objective: &str) -> Self {
        let metrics = metrics.unwrap_or(&Value::Null);
        Self {
            index,
            score: score_of(metrics, objective),
            by_positions: metrics["trades_counted"].as_str() == Some("positions"),
        }
    }
}

pub fn never_traded(metrics: &Value) -> bool {
    metrics["days_traded"]["value"].as_i64() == Some(0)
        && metrics["net_pnl"]["value"].as_i64() == Some(0)
}

pub fn score_of(metrics: &Value, objective: &str) -> Option<f64> {
    let zero = ZERO_WHEN_NEVER_TRADED.contains(&objective) && never_traded(metrics);
    metrics[objective]["value"]
        .as_f64()
        .or_else(|| zero.then_some(0.0))
}

pub fn ranked(objective: &str, candidates: &[Candidate]) -> Vec<usize> {
    let direction = direction_of(objective).unwrap_or(Direction::Maximise);
    ranked_by(direction, counts_trades(objective), candidates)
}

pub fn ranked_by(direction: Direction, by_unit: bool, candidates: &[Candidate]) -> Vec<usize> {
    let maximise = direction == Direction::Maximise;
    let legs_after = |at: usize| by_unit && !candidates[at].by_positions;
    let mut scored: Vec<(usize, f64)> = candidates
        .iter()
        .enumerate()
        .filter_map(|(at, candidate)| candidate.score.map(|score| (at, score)))
        .collect();
    scored.sort_by(|(a, x), (b, y)| {
        let by_score = match maximise {
            true => y.partial_cmp(x),
            false => x.partial_cmp(y),
        };
        legs_after(*a)
            .cmp(&legs_after(*b))
            .then(by_score.unwrap_or(Ordering::Equal))
            .then(candidates[*a].index.cmp(&candidates[*b].index))
    });
    scored.into_iter().map(|(at, _)| at).collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/sweep/ranking.rs"]
mod tests;
