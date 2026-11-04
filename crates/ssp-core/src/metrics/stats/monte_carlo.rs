use super::tail::quantile;
use crate::sweep::seeded::SplitMix64;

const MEDIAN: f64 = 0.5;
const HIGH: f64 = 0.95;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sampling {
    Reshuffle,
    Resample,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TradeSequencePlan {
    pub paths: usize,
    pub seed: u64,
    pub sampling: Sampling,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TradeSequenceOutcome {
    pub max_drawdown_p50: f64,
    pub max_drawdown_p95: f64,
    pub loss_streak_p95: f64,
}

pub fn trade_sequence(nets: &[i128], plan: TradeSequencePlan) -> Option<TradeSequenceOutcome> {
    if nets.len() < 2 || plan.paths == 0 {
        return None;
    }
    let mut seeded = SplitMix64::new(plan.seed);
    let mut path = nets.to_vec();
    let mut drawdowns = Vec::with_capacity(plan.paths);
    let mut streaks = Vec::with_capacity(plan.paths);
    for _ in 0..plan.paths {
        match plan.sampling {
            Sampling::Reshuffle => reshuffle(&mut path, &mut seeded),
            Sampling::Resample => resample(&mut path, nets, &mut seeded),
        }
        let (deepest, streak) = walk(&path);
        drawdowns.push(deepest as f64);
        streaks.push(streak as f64);
    }
    drawdowns.sort_by(f64::total_cmp);
    streaks.sort_by(f64::total_cmp);
    Some(TradeSequenceOutcome {
        max_drawdown_p50: quantile(&drawdowns, MEDIAN)?,
        max_drawdown_p95: quantile(&drawdowns, HIGH)?,
        loss_streak_p95: quantile(&streaks, HIGH)?,
    })
}

fn reshuffle(path: &mut [i128], seeded: &mut SplitMix64) {
    for place in (1..path.len()).rev() {
        let other = seeded.below(place as u64 + 1) as usize;
        path.swap(place, other);
    }
}

fn resample(path: &mut [i128], nets: &[i128], seeded: &mut SplitMix64) {
    for slot in path.iter_mut() {
        *slot = nets[seeded.below(nets.len() as u64) as usize];
    }
}

fn walk(path: &[i128]) -> (i128, usize) {
    let (mut equity, mut peak, mut deepest) = (0i128, 0i128, 0i128);
    let (mut losing, mut longest) = (0usize, 0usize);
    for net in path {
        equity += net;
        peak = peak.max(equity);
        deepest = deepest.max(peak - equity);
        losing = if *net < 0 { losing + 1 } else { 0 };
        longest = longest.max(losing);
    }
    (deepest, longest)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/metrics/stats/monte_carlo.rs"]
mod tests;
