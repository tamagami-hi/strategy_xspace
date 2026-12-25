use super::candle::CandleRun;
use super::candle_run::refused;
use super::candle_walk::walk_groups;
use super::hybrid::{self, HybridRun};
use super::input::{Extras, RunError, RunInput, RunSummary};
use super::stood_in::{StoodIn, catalogue_of_both};
use super::trials::{Trial, TrialProgress, trial_document};
use crate::spec::document::Document;
use std::sync::atomic::AtomicBool;

pub fn run_trials_on_candles(
    input: &RunInput<'_>,
    candles: &CandleRun<'_>,
    extras: &Extras<'_>,
    trials: &[Trial<'_>],
    threads: usize,
    told: Told<'_>,
    stop: &AtomicBool,
) -> Result<(), RunError> {
    let documents = checked_documents(input, trials, |checked| {
        refused(checked, candles, extras.accepted)
    })?;
    let stood = documents
        .first()
        .and_then(|first| StoodIn::of(input, first));
    let input = &StoodIn::over(stood.as_ref(), input);
    walk_groups(
        input,
        candles,
        extras,
        (&documents, trials),
        threads,
        told,
        stop,
    )
}

pub fn run_trials_hybrid(
    input: &RunInput<'_>,
    hybrid: &HybridRun<'_>,
    extras: &Extras<'_>,
    trials: &[Trial<'_>],
    threads: usize,
    told: Told<'_>,
    stop: &AtomicBool,
) -> Result<(), RunError> {
    let documents = checked_documents(input, trials, |checked| {
        hybrid::refused(checked, hybrid, extras.accepted)
    })?;
    let own = (input.catalogue, hybrid.candle_catalogue);
    let first = documents.first();
    let both = first.and_then(|first| catalogue_of_both(first, own.0, own.1));
    let input = &hybrid::over_both(both.as_ref(), input);
    let stood = first.and_then(|first| StoodIn::of(input, first));
    let input = &StoodIn::over(stood.as_ref(), input);
    let trials = (documents.as_slice(), trials);
    hybrid::walk_groups(input, hybrid, extras, trials, threads, told, stop)
}

pub type Told<'a> = (
    &'a mut dyn FnMut(&TrialProgress),
    &'a mut dyn FnMut(usize, &RunSummary),
);

fn checked_documents(
    input: &RunInput<'_>,
    trials: &[Trial<'_>],
    refuse: impl Fn(&RunInput<'_>) -> Result<Document, RunError>,
) -> Result<Vec<Document>, RunError> {
    let mut documents = Vec::with_capacity(trials.len());
    for trial in trials {
        let document = trial_document(input.document, trial.values)?;
        let checked = RunInput {
            document: &document,
            folder: trial.folder,
            ..*input
        };
        documents.push(refuse(&checked)?);
    }
    Ok(documents)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/candle_trials.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/candle_trial_reads.rs"]
mod read_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/stock_spot_trials.rs"]
pub(super) mod stock_spot_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/candle_minute_reads.rs"]
mod minute_read_tests;
