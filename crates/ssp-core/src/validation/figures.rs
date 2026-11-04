use super::cpcv::{CpcvPaths, PathSharpe, summary};
use super::cscv::{Cscv, PBO_THRESHOLD, Selection};
use super::degradation::{Degradation, degradation, loss_probability};
use super::frame::Frame;
use super::report::{Best, Figure, Overfitting, ScopeFigures, Unknown};
use crate::metrics::days::{SeriesDay, series};
use crate::metrics::objective::Direction;
use crate::results::view::ViewDay;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use time::Date;

pub type Series = Option<Vec<(Date, i64)>>;

pub fn series_of(days: &[ViewDay]) -> Series {
    let known = series(days);
    let day = |one: &SeriesDay| one.net_pnl.map(|net| (one.date, net));
    known.iter().map(day).collect()
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScopeTrial {
    pub trial_index: i32,
    pub series: Series,
    pub objective: Option<f64>,
    pub coordinates: Option<Vec<usize>>,
}

#[derive(Debug, Clone)]
pub struct Scope {
    pub window: Option<i32>,
    pub trials: Vec<ScopeTrial>,
    pub others: Vec<Series>,
    pub family_trials: usize,
    pub direction: Direction,
    pub groups: usize,
    pub steps: Vec<usize>,
    pub carries_positions: bool,
    pub stop: Arc<AtomicBool>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScopeResult {
    pub figures: ScopeFigures,
    pub selections: Vec<Selection>,
    pub paths: Vec<PathSharpe>,
}

fn overfitting(found: &Cscv) -> Overfitting {
    Overfitting {
        pbo: found.pbo,
        threshold: PBO_THRESHOLD,
        groups: found.groups,
        combinations: found.selections.len(),
    }
}

fn degraded(found: &Cscv) -> Result<Degradation, Unknown> {
    degradation(&found.selections).ok_or(Unknown::NoInSampleSpread)
}

fn summed(paths: &[PathSharpe], groups: usize) -> Result<CpcvPaths, Unknown> {
    summary(paths, groups).ok_or(Unknown::TooFewTrials)
}

fn lost(found: &Cscv) -> Result<f64, Unknown> {
    loss_probability(&found.selections).ok_or(Unknown::TooFewTrials)
}

pub fn figures(scope: &Scope) -> ScopeResult {
    let (frame, sessions_left_out) = Frame::of(scope);
    let best = frame.best().ok().and_then(|place| {
        let trial = &scope.trials[place];
        Some(Best {
            trial_index: trial.trial_index,
            objective_value: trial.objective?,
        })
    });
    let (sweep, family) = (frame.sweep, frame.family);
    let split = frame.cscv();
    let paths = frame.paths(&split);
    let figures = ScopeFigures {
        window: scope.window,
        trials_total: sweep.total,
        trials_left_out: sweep.left_out,
        family_trials: family.total,
        family_left_out: family.left_out,
        flat_trials: frame.flat_trials(),
        sessions: frame.dates.len(),
        sessions_left_out,
        sessions_per_year: frame.year(),
        carries_positions: scope.carries_positions,
        best,
        adjusted_p_values: Figure::of(family, frame.adjusted()),
        deflated_sharpe: Figure::of(family, frame.deflated()),
        backtest_length: Figure::of(family, frame.length()),
        haircut: Figure::of(family, frame.haircut()),
        t_hurdle: Figure::of(sweep, frame.hurdle()),
        pbo: Figure::of(
            sweep,
            split.as_ref().map(overfitting).map_err(|reason| *reason),
        ),
        degradation: Figure::of(
            sweep,
            split.as_ref().map_err(|reason| *reason).and_then(degraded),
        ),
        out_of_sample_loss: Figure::of(
            sweep,
            split.as_ref().map_err(|reason| *reason).and_then(lost),
        ),
        cpcv_paths: Figure::of(
            sweep,
            paths
                .as_ref()
                .map_err(|reason| *reason)
                .and_then(|found| summed(found, scope.groups)),
        ),
        plateau: Figure::of(sweep, frame.plateau()),
    };
    ScopeResult {
        figures,
        selections: split.map_or_else(|_| Vec::new(), |found| found.selections),
        paths: paths.unwrap_or_default(),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/validation/figures.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/validation/figures_flat.rs"]
mod flat_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/validation/figures_unknown.rs"]
mod unknown_tests;
