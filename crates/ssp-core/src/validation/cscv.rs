use crate::metrics::stats::moments::mean;
use crate::sweep::error::SplitError;
use crate::sweep::groups::{TestGroups, even_groups, symmetric_splits};
use std::ops::Range;
use std::sync::atomic::{AtomicBool, Ordering};

pub const PAPER_GROUPS: usize = 16;
pub const MOST_GROUPS: usize = 20;
pub const PBO_THRESHOLD: f64 = 0.05;
const MOST_SPLITS: usize = 184_756;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Selection {
    pub in_sample: f64,
    pub out_of_sample: f64,
    pub logit: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Cscv {
    pub groups: usize,
    pub pbo: f64,
    pub selections: Vec<Selection>,
    pub splits: Vec<TestGroups>,
    pub chosen: Vec<usize>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CscvError {
    #[error(transparent)]
    Split(#[from] SplitError),
    #[error("CSCV ranks at least two trials")]
    TooFewTrials,
    #[error("the trials do not share their sessions")]
    Ragged,
    #[error("the job stopped")]
    Stopped,
    #[error("a half of the sessions holds fewer than two")]
    ShortHalf,
    #[error("a trial earned one amount other than zero on every session of a half")]
    ConstantHalf,
}

#[derive(Debug, Clone, Copy)]
pub(super) struct Block {
    count: f64,
    mean: f64,
    spread: f64,
}

impl Block {
    pub(super) fn of(values: &[f64]) -> Self {
        let centre = mean(values).unwrap_or_default();
        Self {
            count: values.len() as f64,
            mean: centre,
            spread: values.iter().map(|value| (value - centre).powi(2)).sum(),
        }
    }

    pub(super) fn sharpe(self) -> Result<f64, CscvError> {
        if self.count < 2.0 {
            return Err(CscvError::ShortHalf);
        }
        if self.spread > 0.0 {
            return Ok(self.mean / (self.spread / (self.count - 1.0)).sqrt());
        }
        if self.mean == 0.0 {
            return Ok(0.0);
        }
        Err(CscvError::ConstantHalf)
    }

    pub(super) fn with(self, other: Self) -> Self {
        let count = self.count + other.count;
        let gap = other.mean - self.mean;
        Self {
            count,
            mean: self.mean + gap * other.count / count,
            spread: self.spread + other.spread + gap * gap * self.count * other.count / count,
        }
    }
}

struct Trial {
    blocks: Vec<Block>,
}

impl Trial {
    fn of(series: &[f64], groups: &[Range<usize>]) -> Self {
        let block = |group: &Range<usize>| Block::of(&series[group.clone()]);
        Self {
            blocks: groups.iter().map(block).collect(),
        }
    }

    fn sharpe(&self, groups: &[usize]) -> Result<f64, CscvError> {
        let chosen = groups.iter().map(|group| self.blocks[*group]);
        chosen
            .reduce(Block::with)
            .ok_or(CscvError::ShortHalf)?
            .sharpe()
    }
}

fn sharpes(trials: &[Trial], groups: &[usize]) -> Result<Vec<f64>, CscvError> {
    trials.iter().map(|trial| trial.sharpe(groups)).collect()
}

fn first_highest(values: &[f64]) -> usize {
    let mut chosen = 0;
    for (place, value) in values.iter().enumerate() {
        if *value > values[chosen] {
            chosen = place;
        }
    }
    chosen
}

fn rank_of(value: f64, values: &[f64]) -> f64 {
    let below = values.iter().filter(|other| **other < value).count();
    let level = values.iter().filter(|other| **other == value).count();
    below as f64 + (level as f64 + 1.0) / 2.0
}

fn selected(
    trials: &[Trial],
    test: &[usize],
    groups: usize,
) -> Result<(Selection, usize), CscvError> {
    let train: Vec<usize> = (0..groups).filter(|one| !test.contains(one)).collect();
    let held = sharpes(trials, &train)?;
    let tried = sharpes(trials, test)?;
    let chosen = first_highest(&held);
    let share = rank_of(tried[chosen], &tried) / (trials.len() + 1) as f64;
    let selection = Selection {
        in_sample: held[chosen],
        out_of_sample: tried[chosen],
        logit: (share / (1.0 - share)).ln(),
    };
    Ok((selection, chosen))
}

pub fn cscv(series: &[Vec<f64>], groups: usize) -> Result<Cscv, CscvError> {
    cscv_until(series, groups, &AtomicBool::new(false))
}

pub fn cscv_until(
    series: &[Vec<f64>],
    groups: usize,
    stop: &AtomicBool,
) -> Result<Cscv, CscvError> {
    if series.len() < 2 {
        return Err(CscvError::TooFewTrials);
    }
    let days = series[0].len();
    if series.iter().any(|one| one.len() != days) {
        return Err(CscvError::Ragged);
    }
    let splits = symmetric_splits(groups, MOST_SPLITS)?;
    let blocks = even_groups(days, groups)?;
    let trials: Vec<Trial> = series.iter().map(|one| Trial::of(one, &blocks)).collect();
    let mut selections = Vec::with_capacity(splits.len());
    let mut chosen = Vec::with_capacity(splits.len());
    for test in &splits {
        if stop.load(Ordering::Relaxed) {
            return Err(CscvError::Stopped);
        }
        let (selection, trial) = selected(&trials, test, groups)?;
        selections.push(selection);
        chosen.push(trial);
    }
    let overfit = selections.iter().filter(|one| one.logit <= 0.0).count();
    Ok(Cscv {
        groups,
        pbo: overfit as f64 / selections.len() as f64,
        selections,
        splits,
        chosen,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/validation/cscv.rs"]
mod tests;
