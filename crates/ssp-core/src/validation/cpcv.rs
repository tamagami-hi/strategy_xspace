use super::cscv::{Block, Cscv, CscvError};
use crate::metrics::stats::moments::sample_sd;
use crate::metrics::stats::tail::quantile;
use crate::sweep::groups::{even_groups, path_ids};
use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};

const MIDDLE: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathSharpe {
    pub path: i32,
    pub sharpe: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct CpcvPaths {
    pub paths: usize,
    pub groups: usize,
    pub median: f64,
    pub spread: Option<f64>,
    pub below_zero: f64,
}

pub fn path_sharpes(series: &[Vec<f64>], found: &Cscv) -> Result<Vec<PathSharpe>, CscvError> {
    path_sharpes_until(series, found, &AtomicBool::new(false))
}

pub fn path_sharpes_until(
    series: &[Vec<f64>],
    found: &Cscv,
    stop: &AtomicBool,
) -> Result<Vec<PathSharpe>, CscvError> {
    let days = series.first().map_or(0, Vec::len);
    let groups = even_groups(days, found.groups)?;
    let ids = path_ids(&found.splits, found.groups);
    let count = ids.iter().flatten().max().map_or(0, |last| last + 1);
    let mut paths: Vec<Option<Block>> = vec![None; count];
    for ((test, joins), chosen) in found.splits.iter().zip(&ids).zip(&found.chosen) {
        if stop.load(Ordering::Relaxed) {
            return Err(CscvError::Stopped);
        }
        for (group, path) in test.iter().zip(joins) {
            let piece = Block::of(&series[*chosen][groups[*group].clone()]);
            paths[*path] = Some(paths[*path].map_or(piece, |held| held.with(piece)));
        }
    }
    let sharpe_of = |(path, block): (usize, Option<Block>)| {
        Ok(PathSharpe {
            path: path as i32,
            sharpe: block.ok_or(CscvError::ShortHalf)?.sharpe()?,
        })
    };
    paths.into_iter().enumerate().map(sharpe_of).collect()
}

pub fn summary(paths: &[PathSharpe], groups: usize) -> Option<CpcvPaths> {
    let mut sorted: Vec<f64> = paths.iter().map(|one| one.sharpe).collect();
    sorted.sort_by(f64::total_cmp);
    let below = sorted.iter().filter(|sharpe| **sharpe < 0.0).count();
    Some(CpcvPaths {
        paths: sorted.len(),
        groups,
        median: quantile(&sorted, MIDDLE)?,
        spread: sample_sd(&sorted),
        below_zero: below as f64 / sorted.len() as f64,
    })
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/validation/cpcv.rs"]
mod tests;
