use super::candle::CandleRun;
use super::candle_run::{CandleRan, finished, refused, simulated};
use super::hybrid::{self, HybridRun};
use super::input::{Accepted, Extras, Progress, RunError, RunInput, RunSummary};
use super::purge::spanning;
use super::trials::{Trial, TrialProgress, trial_document};
use crate::spec::document::Document;
use std::sync::atomic::AtomicBool;

#[derive(Debug, Clone, Copy)]
enum Walked<'a> {
    Candles(&'a CandleRun<'a>),
    Hybrid(&'a HybridRun<'a>),
}

impl Walked<'_> {
    fn refused(self, input: &RunInput<'_>, accepted: Accepted) -> Result<Document, RunError> {
        match self {
            Self::Candles(candles) => refused(input, candles, accepted),
            Self::Hybrid(run) => hybrid::refused(input, run, accepted),
        }
    }

    fn simulated(
        self,
        input: &RunInput<'_>,
        document: (Document, Option<u64>),
        extras: &Extras<'_>,
        progress: &mut dyn FnMut(&Progress),
        stop: &AtomicBool,
    ) -> Result<CandleRan, RunError> {
        match self {
            Self::Candles(candles) => simulated(input, document, candles, extras, progress, stop),
            Self::Hybrid(run) => hybrid::simulated(input, document, run, extras, progress, stop),
        }
    }

    fn finished(
        self,
        input: &RunInput<'_>,
        extras: &Extras<'_>,
        ran: CandleRan,
        dropped: Option<usize>,
    ) -> Result<RunSummary, RunError> {
        match self {
            Self::Candles(candles) => {
                finished(input, candles, extras.risk_free_rates, ran, (dropped, None))
            }
            Self::Hybrid(run) => hybrid::hybrid_finished(input, run, extras, ran, dropped),
        }
    }
}

pub fn run_trials_on_candles(
    input: &RunInput<'_>,
    candles: &CandleRun<'_>,
    extras: &Extras<'_>,
    trials: &[Trial<'_>],
    progress: &mut dyn FnMut(&TrialProgress),
    done: &mut dyn FnMut(usize, &RunSummary),
    stop: &AtomicBool,
) -> Result<(), RunError> {
    let walked = Walked::Candles(candles);
    run_walked(input, walked, extras, trials, (progress, done), stop)
}

pub fn run_trials_hybrid(
    input: &RunInput<'_>,
    hybrid: &HybridRun<'_>,
    extras: &Extras<'_>,
    trials: &[Trial<'_>],
    progress: &mut dyn FnMut(&TrialProgress),
    done: &mut dyn FnMut(usize, &RunSummary),
    stop: &AtomicBool,
) -> Result<(), RunError> {
    let walked = Walked::Hybrid(hybrid);
    run_walked(input, walked, extras, trials, (progress, done), stop)
}

type Told<'a> = (
    &'a mut dyn FnMut(&TrialProgress),
    &'a mut dyn FnMut(usize, &RunSummary),
);

fn run_walked(
    input: &RunInput<'_>,
    walked: Walked<'_>,
    extras: &Extras<'_>,
    trials: &[Trial<'_>],
    (progress, done): Told<'_>,
    stop: &AtomicBool,
) -> Result<(), RunError> {
    let mut documents = Vec::with_capacity(trials.len());
    for trial in trials {
        let document = trial_document(input.document, trial.values)?;
        let checked = RunInput {
            document: &document,
            folder: trial.folder,
            ..*input
        };
        documents.push(walked.refused(&checked, extras.accepted)?);
    }
    let total = trials.len();
    let mut days = (0, 0);
    for (index, (document, trial)) in documents.into_iter().zip(trials).enumerate() {
        let one = RunInput {
            document: &document,
            folder: trial.folder,
            ..*input
        };
        let mut report = |day: &Progress| {
            days = (day.days_done, day.days_total);
            progress(&TrialProgress {
                trials_done: index,
                trials_running: 1,
                trials_total: total,
                days_done: day.days_done,
                days_total: day.days_total,
            });
        };
        let whole = (document.clone(), None);
        let mut ran = walked.simulated(&one, whole, extras, &mut report, stop)?;
        let entered = ran.simulated.trades.len();
        if let Some(embargo) = extras.embargo {
            while let Some(end) = spanning(&ran.simulated, embargo)? {
                let shorter = (document.clone(), Some(end));
                ran = walked.simulated(&one, shorter, extras, &mut report, stop)?;
            }
        }
        let kept = ran.simulated.trades.len();
        let dropped = extras.embargo.map(|_| entered.saturating_sub(kept));
        let summary = walked.finished(&one, extras, ran, dropped)?;
        done(index, &summary);
        progress(&TrialProgress {
            trials_done: index + 1,
            trials_running: 0,
            trials_total: total,
            days_done: days.0,
            days_total: days.1,
        });
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/candle_trials.rs"]
mod tests;
