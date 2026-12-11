use super::candle::CandleRun;
use super::candle_run::{finished, refused, simulated};
use super::days::Simulated;
use super::input::{Extras, Progress, RunError, RunInput, RunSummary};
use super::purge::spanning;
use super::trials::{Trial, TrialProgress, trial_document};
use std::sync::atomic::AtomicBool;

const HELD_PAST: &str =
    "a trade on candles held past its window's end waits on C1's later tasks (E1 T4)";

pub fn run_trials_on_candles(
    input: &RunInput<'_>,
    candles: &CandleRun<'_>,
    extras: &Extras<'_>,
    trials: &[Trial<'_>],
    progress: &mut dyn FnMut(&TrialProgress),
    done: &mut dyn FnMut(usize, &RunSummary),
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
        documents.push(refused(&checked, candles, extras.accepted)?);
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
        let ran = simulated(&one, document.clone(), candles, extras, &mut report, stop)?;
        let dropped = extras
            .embargo
            .map(|embargo| held_out(&ran.simulated, embargo))
            .transpose()?;
        let summary = finished(&one, candles, extras.risk_free_rates, ran, dropped)?;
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

fn held_out(simulated: &Simulated, embargo: usize) -> Result<usize, RunError> {
    match spanning(simulated, embargo)? {
        None => Ok(0),
        Some(_) => Err(RunError::Unsupported(HELD_PAST.to_string())),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/candle_trials.rs"]
mod tests;
