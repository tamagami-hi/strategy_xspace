use crate::whatif::ranked::{FIRST, Kept, NotRanked, SCORED_FROM};
use std::collections::BTreeSet;

const WIDTH_AT_LEAST_OF_MINUTE: usize = 5;
const CLOSE_WITHIN: f64 = 0.25;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathGap {
    pub path: usize,
    pub average: f64,
    pub largest: f64,
    pub now: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Gaps {
    pub until: usize,
    pub within: f64,
    pub close: usize,
    pub closest: Vec<PathGap>,
}

pub fn gaps(kept: &Kept<'_>, first_days: &[u32], index: &[Option<f64>]) -> Result<Gaps, NotRanked> {
    let last = index.len().saturating_sub(1);
    let until = last.min(kept.spots.minutes() - 1);
    if until < SCORED_FROM {
        return Err(NotRanked::TooEarly);
    }
    let edges = kept.edges;
    let half = |minute: usize| f64::from(edges.upper[minute] - edges.lower[minute]) / 2.0;
    let least = half(WIDTH_AT_LEAST_OF_MINUTE);
    let mut width = least;
    let (mut widths, mut counted) = (0.0, 0_u32);
    let mut every: Vec<PathGap> = (0..kept.spots.paths())
        .map(|path| PathGap {
            path,
            average: 0.0,
            largest: 0.0,
            now: 0.0,
        })
        .collect();
    for (minute, real) in index.iter().enumerate().take(until + 1).skip(1) {
        if !half(minute).is_nan() {
            width = half(minute).max(least);
        }
        let Some(real) = real else {
            continue;
        };
        widths += width;
        counted += 1;
        for (held, value) in every.iter_mut().zip(kept.spots.at(minute)) {
            held.now = f64::from(*value) - real;
            held.average += held.now.abs();
            held.largest = held.largest.max(held.now.abs());
        }
    }
    if counted == 0 {
        return Err(NotRanked::NoIndex);
    }
    let within = CLOSE_WITHIN * widths / f64::from(counted);
    every
        .iter_mut()
        .for_each(|held| held.average /= f64::from(counted));
    every.retain(|held| held.average <= within);
    every.sort_by(|a, b| a.average.total_cmp(&b.average).then(a.path.cmp(&b.path)));
    let close = every.len();
    let mut listed = BTreeSet::new();
    every.retain(|held| listed.len() < FIRST && listed.insert(first_days[held.path]));
    Ok(Gaps {
        until,
        within,
        close,
        closest: every,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/gaps.rs"]
mod tests;
