use super::adjusted::{benjamini_hochberg, benjamini_yekutieli, holm};
use super::cpcv::{PathSharpe, path_sharpes_until};
use super::cscv::{Cscv, CscvError, cscv_until};
use super::deflated::{
    DSR_THRESHOLD, average_correlation, deflated, effective_trials, min_backtest_years,
    sharpe_variance,
};
use super::figures::{Scope, ScopeTrial, Series};
use super::haircut::{Haircuts, T_HURDLE, haircuts};
use super::plateau::{Cell, Plateau, plateau};
use super::report::{AdjustedP, BacktestLength, Counts, DeflatedSharpe, Hurdle, Unknown};
use crate::metrics::objective::Direction;
use crate::metrics::stats::annual::sessions_per_year;
use crate::metrics::stats::distribution::normal_cdf;
use crate::metrics::stats::inference::{SharpeSample, newey_west_lags, newey_west_t};
use crate::sweep::error::SplitError;
use std::collections::BTreeSet;
use time::Date;

const LEAST_SESSIONS: usize = 4;
const NO_EDGE: f64 = 0.0;
const NORMAL_SKEW: f64 = 0.0;
const NORMAL_KURTOSIS: f64 = 3.0;

fn is_flat(row: &[f64]) -> bool {
    row.iter().all(|value| *value == 0.0)
}

fn sample_of(row: &[f64]) -> Result<SharpeSample, Unknown> {
    if is_flat(row) {
        return Ok(SharpeSample {
            daily_sharpe: NO_EDGE,
            skew: NORMAL_SKEW,
            kurtosis: NORMAL_KURTOSIS,
            sessions: row.len(),
        });
    }
    SharpeSample::of(row).ok_or(Unknown::ConstantSeries)
}

fn t_of(row: &[f64], lags: usize) -> Result<f64, Unknown> {
    if is_flat(row) {
        return Ok(NO_EDGE);
    }
    newey_west_t(row, lags).ok_or(Unknown::ConstantSeries)
}

fn reason_of(error: CscvError) -> Unknown {
    match error {
        CscvError::Stopped => Unknown::Stopped,
        CscvError::TooFewTrials => Unknown::TooFewTrials,
        CscvError::ConstantHalf => Unknown::ConstantSeries,
        CscvError::Ragged => Unknown::RaggedSeries,
        CscvError::ShortHalf => Unknown::TooFewSessions,
        CscvError::Split(SplitError::TooManySplits { .. }) => Unknown::TooManySplits,
        CscvError::Split(SplitError::GroupsAboveDays { .. }) => Unknown::GroupsAboveSessions,
        CscvError::Split(_) => Unknown::GroupsNotEven,
    }
}

struct Corrections {
    holm: Vec<f64>,
    hochberg: Vec<f64>,
    yekutieli: Vec<f64>,
}

fn corrections(p_values: &[f64]) -> Result<Corrections, Unknown> {
    Ok(Corrections {
        holm: holm(p_values).ok_or(Unknown::NoPValue)?,
        hochberg: benjamini_hochberg(p_values).ok_or(Unknown::NoPValue)?,
        yekutieli: benjamini_yekutieli(p_values).ok_or(Unknown::NoPValue)?,
    })
}

pub(super) struct Frame<'a> {
    scope: &'a Scope,
    pub(super) dates: Vec<Date>,
    rows: Vec<Vec<f64>>,
    pub(super) sweep: Counts,
    pub(super) family: Counts,
}

fn shared_dates(every: &[&Series]) -> (Vec<Date>, usize) {
    let known = every.iter().filter_map(|one| one.as_ref());
    let sets: Vec<BTreeSet<Date>> = known
        .map(|days| days.iter().map(|(date, _)| *date).collect())
        .collect();
    let seen: BTreeSet<Date> = sets.iter().flatten().copied().collect();
    let held_by_all = |date: &Date| sets.iter().all(|set| set.contains(date));
    let shared: Vec<Date> = seen.iter().copied().filter(held_by_all).collect();
    let left_out = seen.len() - shared.len();
    (shared, left_out)
}

fn on_dates(days: &[(Date, i64)], dates: &[Date]) -> Vec<f64> {
    let held = days
        .iter()
        .filter(|(date, _)| dates.binary_search(date).is_ok());
    held.map(|(_, net)| *net as f64).collect()
}

impl<'a> Frame<'a> {
    pub(super) fn of(scope: &'a Scope) -> (Self, usize) {
        let own = scope.trials.iter().map(|trial| &trial.series);
        let every: Vec<&Series> = own.chain(&scope.others).collect();
        let (dates, sessions_left_out) = shared_dates(&every);
        let known = every.iter().filter_map(|one| one.as_ref());
        let rows: Vec<Vec<f64>> = known.map(|days| on_dates(days, &dates)).collect();
        let total = scope.family_trials.max(every.len());
        let sweep = Counts {
            total: scope.trials.len(),
            left_out: scope
                .trials
                .iter()
                .filter(|one| one.series.is_none())
                .count(),
        };
        let family = Counts {
            total,
            left_out: total - rows.len(),
        };
        let frame = Self {
            scope,
            dates,
            rows,
            sweep,
            family,
        };
        (frame, sessions_left_out)
    }

    fn sweep_rows(&self) -> Result<&[Vec<f64>], Unknown> {
        if self.sweep.left_out > 0 {
            return Err(Unknown::TrialLeftOut);
        }
        Ok(&self.rows[..self.sweep.total])
    }

    fn family_rows(&self) -> Result<&[Vec<f64>], Unknown> {
        if self.family.left_out > 0 {
            return Err(Unknown::TrialLeftOut);
        }
        if self.dates.len() < LEAST_SESSIONS {
            return Err(Unknown::TooFewSessions);
        }
        Ok(&self.rows)
    }

    fn samples(&self) -> Result<Vec<SharpeSample>, Unknown> {
        let each = self.family_rows()?.iter().map(|row| sample_of(row));
        each.collect()
    }

    pub(super) fn best(&self) -> Result<usize, Unknown> {
        let rows = self.sweep_rows()?;
        let is_better = |value: f64, kept: f64| match self.scope.direction {
            Direction::Maximise => value > kept,
            Direction::Minimise => value < kept,
        };
        let mut chosen: Option<(usize, f64)> = None;
        let scored = self.scope.trials.iter().zip(rows).enumerate();
        for (place, (trial, row)) in scored {
            let Some(value) = trial.objective else {
                if is_flat(row) {
                    continue;
                }
                return Err(Unknown::ObjectiveUnknown);
            };
            if chosen.is_none_or(|(_, kept)| is_better(value, kept)) {
                chosen = Some((place, value));
            }
        }
        let empty = self.scope.trials.is_empty();
        let reason = if empty {
            Unknown::TooFewTrials
        } else {
            Unknown::ObjectiveUnknown
        };
        chosen.map(|(place, _)| place).ok_or(reason)
    }

    pub(super) fn flat_trials(&self) -> usize {
        if self.dates.is_empty() {
            return 0;
        }
        self.rows.iter().filter(|row| is_flat(row)).count()
    }

    pub(super) fn year(&self) -> Option<f64> {
        let (first, last) = (self.dates.first()?, self.dates.last()?);
        sessions_per_year(self.dates.len(), *first, *last)
    }

    pub(super) fn adjusted(&self) -> Result<Vec<AdjustedP>, Unknown> {
        let family = self.family_rows()?;
        let lags = newey_west_lags(self.dates.len());
        let each = family.iter().map(|row| t_of(row, lags));
        let t_values = each.collect::<Result<Vec<f64>, Unknown>>()?;
        let p_values: Vec<f64> = t_values.iter().map(|t| normal_cdf(-t)).collect();
        let adjusted = corrections(&p_values)?;
        let row = |(at, trial): (usize, &ScopeTrial)| AdjustedP {
            trial_index: trial.trial_index,
            t: t_values[at],
            p_value: p_values[at],
            holm: adjusted.holm[at],
            benjamini_hochberg: adjusted.hochberg[at],
            benjamini_yekutieli: adjusted.yekutieli[at],
        };
        Ok(self.scope.trials.iter().enumerate().map(row).collect())
    }

    fn effective(&self) -> Result<(f64, Option<f64>), Unknown> {
        let correlation = average_correlation(self.family_rows()?);
        let trials = self.family.total as f64;
        let shrunk = correlation.map_or(trials, |found| effective_trials(trials, found));
        Ok((shrunk, correlation))
    }

    pub(super) fn deflated(&self) -> Result<DeflatedSharpe, Unknown> {
        let samples = self.samples()?;
        let best = self.best()?;
        let chosen = samples[best];
        chosen.se_mertens_opdyke().ok_or(Unknown::NoSharpeError)?;
        let sharpes: Vec<f64> = samples.iter().map(|one| one.daily_sharpe).collect();
        let variance = sharpe_variance(&sharpes).ok_or(Unknown::TooFewTrials)?;
        let (effective, correlation) = self.effective()?;
        let found = deflated(&chosen, effective, variance).ok_or(Unknown::TooFewTrials)?;
        let is_varied = !is_flat(&self.rows[best]);
        let moment = |value: f64| is_varied.then_some(value);
        Ok(DeflatedSharpe {
            probability: found.probability,
            threshold: DSR_THRESHOLD,
            sharpe: chosen.daily_sharpe,
            benchmark: found.benchmark,
            trials: self.family.total,
            effective_trials: effective,
            average_correlation: correlation,
            sharpe_variance: variance,
            skew: moment(chosen.skew),
            kurtosis: moment(chosen.kurtosis),
        })
    }

    pub(super) fn length(&self) -> Result<BacktestLength, Unknown> {
        let samples = self.samples()?;
        let best = self.best()?;
        let year = self.year().ok_or(Unknown::TooFewSessions)?;
        let (effective, _) = self.effective()?;
        let annual_sharpe = samples[best].daily_sharpe * year.sqrt();
        if annual_sharpe <= 0.0 {
            return Err(Unknown::SharpeNotPositive);
        }
        let years = min_backtest_years(effective, annual_sharpe);
        Ok(BacktestLength {
            years: years.ok_or(Unknown::TooFewTrials)?,
            years_available: self.dates.len() as f64 / year,
            annual_sharpe,
            effective_trials: effective,
        })
    }

    pub(super) fn haircut(&self) -> Result<Haircuts, Unknown> {
        let samples = self.samples()?;
        let best = self.best()?;
        if samples[best].daily_sharpe <= 0.0 {
            return Err(Unknown::SharpeNotPositive);
        }
        let sharpes: Vec<f64> = samples.iter().map(|one| one.daily_sharpe).collect();
        haircuts(&sharpes, self.dates.len(), best).ok_or(Unknown::NoSharpeError)
    }

    pub(super) fn hurdle(&self) -> Result<Hurdle, Unknown> {
        let best = self.best()?;
        let rows = self.sweep_rows()?;
        if self.dates.len() < LEAST_SESSIONS {
            return Err(Unknown::TooFewSessions);
        }
        let lags = newey_west_lags(self.dates.len());
        Ok(Hurdle {
            t: t_of(&rows[best], lags)?,
            hurdle: T_HURDLE,
        })
    }

    pub(super) fn cscv(&self) -> Result<Cscv, Unknown> {
        let rows = self.sweep_rows()?;
        let stop = self.scope.stop.as_ref();
        cscv_until(rows, self.scope.groups, stop).map_err(reason_of)
    }

    pub(super) fn paths(&self, split: &Result<Cscv, Unknown>) -> Result<Vec<PathSharpe>, Unknown> {
        if self.scope.carries_positions {
            return Err(Unknown::CarriesPositions);
        }
        let found = split.as_ref().map_err(|reason| *reason)?;
        let stop = self.scope.stop.as_ref();
        path_sharpes_until(self.sweep_rows()?, found, stop).map_err(reason_of)
    }

    pub(super) fn plateau(&self) -> Result<Plateau, Unknown> {
        let best = self.best()?;
        let rows = self.sweep_rows()?;
        let mut cells = Vec::with_capacity(rows.len());
        let mut chosen = None;
        for (place, (trial, row)) in self.scope.trials.iter().zip(rows).enumerate() {
            let Some(objective) = trial.objective else {
                continue;
            };
            let coordinates = trial.coordinates.clone().ok_or(Unknown::OffTheGrid)?;
            if place == best {
                chosen = Some(cells.len());
            }
            cells.push(Cell {
                coordinates,
                objective,
                net_pnl: row.iter().sum(),
            });
        }
        let chosen = chosen.ok_or(Unknown::ObjectiveUnknown)?;
        let found = plateau(&cells, chosen, &self.scope.steps, self.scope.direction);
        found.ok_or(Unknown::NoNeighbours)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/validation/frame.rs"]
mod tests;
