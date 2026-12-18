use super::candle::CandleRun;
use super::candle_run::{CandleRan, finished, refused, simulated};
use super::hybrid::{self, HybridRun};
use super::input::{Accepted, Extras, Progress, RunError, RunInput, RunSummary};
use super::purge::spanning;
use super::threads::panicked;
use super::trials::{Trial, TrialProgress, trial_document};
use crate::spec::document::Document;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{self, Receiver};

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
    threads: usize,
    told: Told<'_>,
    stop: &AtomicBool,
) -> Result<(), RunError> {
    let walked = Walked::Candles(candles);
    run_walked(input, walked, extras, (trials, threads), told, stop)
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
    let walked = Walked::Hybrid(hybrid);
    run_walked(input, walked, extras, (trials, threads), told, stop)
}

pub type Told<'a> = (
    &'a mut dyn FnMut(&TrialProgress),
    &'a mut dyn FnMut(usize, &RunSummary),
);

enum Heard {
    Day(Progress),
    Ended(usize, Box<Result<RunSummary, RunError>>),
}

fn checked_documents(
    input: &RunInput<'_>,
    walked: Walked<'_>,
    extras: &Extras<'_>,
    trials: &[Trial<'_>],
) -> Result<Vec<Document>, RunError> {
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
    Ok(documents)
}

fn one_trial(
    input: &RunInput<'_>,
    walked: Walked<'_>,
    extras: &Extras<'_>,
    (document, trial): (&Document, &Trial<'_>),
    report: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<RunSummary, RunError> {
    let one = RunInput {
        document,
        folder: trial.folder,
        ..*input
    };
    let whole = (document.clone(), None);
    let mut ran = walked.simulated(&one, whole, extras, report, stop)?;
    let entered = ran.simulated.trades.len();
    if let Some(embargo) = extras.embargo {
        while let Some(end) = spanning(&ran.simulated, embargo)? {
            let shorter = (document.clone(), Some(end));
            ran = walked.simulated(&one, shorter, extras, report, stop)?;
        }
    }
    let kept = ran.simulated.trades.len();
    let dropped = extras.embargo.map(|_| entered.saturating_sub(kept));
    walked.finished(&one, extras, ran, dropped)
}

fn run_walked(
    input: &RunInput<'_>,
    walked: Walked<'_>,
    extras: &Extras<'_>,
    (trials, threads): (&[Trial<'_>], usize),
    told: Told<'_>,
    stop: &AtomicBool,
) -> Result<(), RunError> {
    let documents = checked_documents(input, walked, extras, trials)?;
    let total = trials.len();
    let workers = threads.clamp(1, total.max(1));
    let next = AtomicUsize::new(0);
    let failed = AtomicBool::new(false);
    let (tell, heard) = mpsc::channel();
    std::thread::scope(|scope| {
        for _ in 0..workers {
            let tell = tell.clone();
            let (documents, next, failed) = (&documents, &next, &failed);
            scope.spawn(move || {
                while !failed.load(Ordering::Relaxed) {
                    let index = next.fetch_add(1, Ordering::Relaxed);
                    let (Some(document), Some(trial)) = (documents.get(index), trials.get(index))
                    else {
                        break;
                    };
                    let mut report = |day: &Progress| {
                        tell.send(Heard::Day(*day)).ok();
                    };
                    let ended = catch_unwind(AssertUnwindSafe(|| {
                        one_trial(input, walked, extras, (document, trial), &mut report, stop)
                    }))
                    .unwrap_or_else(|payload| Err(panicked(payload.as_ref())));
                    failed.fetch_or(ended.is_err(), Ordering::Relaxed);
                    if tell.send(Heard::Ended(index, Box::new(ended))).is_err() {
                        break;
                    }
                }
            });
        }
        drop(tell);
        listen(heard, (total, workers), told)
    })
}

fn listen(
    heard: Receiver<Heard>,
    (total, workers): (usize, usize),
    (progress, done): Told<'_>,
) -> Result<(), RunError> {
    let mut finished = 0;
    let mut days = (0, 0);
    let mut first = None;
    for message in heard {
        match message {
            Heard::Day(day) => days = (day.days_done, day.days_total),
            Heard::Ended(index, ended) => {
                finished += 1;
                match *ended {
                    Ok(summary) => done(index, &summary),
                    Err(error) => {
                        first.get_or_insert(error);
                    }
                }
            }
        }
        progress(&TrialProgress {
            trials_done: finished,
            trials_running: workers.min(total - finished),
            trials_total: total,
            days_done: days.0,
            days_total: days.1,
        });
    }
    first.map_or(Ok(()), Err)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/candle_trials.rs"]
mod tests;
