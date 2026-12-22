use super::days::{Keep, Prepared, Wave, run_days_of, simulate_wave};
use super::expressions::{expression_states, warm_dates};
use super::input::{
    Extras, Progress, RunError, RunInput, RunSummary, archive_days, refused_candles,
};
use super::purge::{Settled, label_of, settled};
use super::run::{applied, labelled_view, record, refuse};
use super::session::RunDays;
use super::write::write_trial;
use crate::results::daily::DayStatus;
use crate::spec::document::Document;
use crate::spec::issue::{Code, Issue, Pointer};
use crate::spec::read_params::defaults;
use crate::spec::resolve::resolve;
use crate::spec::values::ParamValues;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use time::Date;

pub const WAVE_BUDGET_BYTES: usize = 64 * 1024 * 1024;
pub const STATE_ROW_BYTES: usize = 1024;

#[derive(Debug, Clone, Copy)]
pub struct Trial<'a> {
    pub values: &'a ParamValues,
    pub folder: &'a Path,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrialProgress {
    pub trials_done: usize,
    pub trials_running: usize,
    pub trials_total: usize,
    pub days_done: u32,
    pub days_total: u32,
}

fn state_bytes(document: &Document, days: usize) -> usize {
    let entries = document.every_leg().map(|leg| {
        let again = leg.reentry.as_ref().map_or(0, |reentry| {
            reentry.max_count.literal().unwrap_or(0) as usize
        });
        1 + again
    });
    let cycles = document.overall_reentry.as_ref().map_or(1, |reentry| {
        1 + reentry.max_count.literal().unwrap_or(0) as usize
    });
    let fills_a_day = 2 * cycles * entries.sum::<usize>();
    days.max(1)
        .saturating_mul((fills_a_day + 1).saturating_mul(STATE_ROW_BYTES))
}

pub fn wave_size(document: &Document, days: usize, trials: usize) -> usize {
    (WAVE_BUDGET_BYTES / state_bytes(document, days)).clamp(1, trials.max(1))
}

fn warm_dates_of(
    input: &RunInput<'_>,
    documents: &[Document],
    run_days: &RunDays,
) -> Result<Option<Vec<Date>>, RunError> {
    let applied: Vec<Document> = documents.iter().map(applied).collect();
    let fields = &input.fields;
    let states = expression_states(&applied, (fields.data_mode, fields.bar_timeframe))?;
    let warms = states.iter().flatten().any(|state| {
        let held = state.lock().unwrap_or_else(|poison| poison.into_inner());
        held.needs_warm_up()
    });
    match (warms, applied.first()) {
        (true, Some(first)) => Ok(Some(warm_dates(input, first, Some(run_days))?)),
        _ => Ok(None),
    }
}

pub fn trial_document(given: &Document, values: &ParamValues) -> Result<Document, RunError> {
    let mut held = defaults(&given.parameters);
    held.extend(
        values
            .iter()
            .map(|(name, value)| (name.clone(), value.clone())),
    );
    resolve(given, &held).ok_or_else(|| {
        let path = Pointer::root().key("parameters");
        let message = "a trial's value does not fit its parameter's use";
        RunError::Invalid(vec![Issue::new(Code::ParamType, &path, message)])
    })
}

pub fn run_trials(
    input: &RunInput<'_>,
    extras: &Extras<'_>,
    trials: &[Trial<'_>],
    threads: usize,
    progress: &mut dyn FnMut(&TrialProgress),
    done: &mut dyn FnMut(usize, &RunSummary),
    stop: &AtomicBool,
) -> Result<(), RunError> {
    let mut documents = Vec::with_capacity(trials.len());
    for trial in trials {
        let document = trial_document(input.document, trial.values)?;
        let checked = RunInput {
            document: &document,
            ..*input
        };
        documents.push(refuse(&checked, extras.accepted)?);
    }
    let Some(first) = documents.first() else {
        return Ok(());
    };
    let run_days = run_days_of(input, first)?;
    let warm = warm_dates_of(input, &documents, &run_days)?;
    let size = wave_size(first, run_days.dates.len(), documents.len());
    let total = documents.len();
    let mut finished = 0;
    for (wave_documents, wave_trials) in documents.chunks(size).zip(trials.chunks(size)) {
        let held: Vec<Document> = wave_documents.iter().map(applied).collect();
        let wave = Wave {
            documents: &held,
            in_run: None,
            risk_free_rates: extras.risk_free_rates,
            market_rows: extras.market_rows,
            minute_rows: extras.minute_rows,
            threads,
            keep: Keep::TRIAL,
            entries_end: &[],
            ticks: None,
            prepared: Some(Prepared {
                days: &run_days,
                warm_dates: warm.as_deref(),
            }),
        };
        let mut days = (0, 0);
        let mut report = |day: &Progress| {
            days = (day.days_done, day.days_total);
            progress(&TrialProgress {
                trials_done: finished,
                trials_running: wave_documents.len(),
                trials_total: total,
                days_done: day.days_done,
                days_total: day.days_total,
            });
        };
        let results = simulate_wave(input, &wave, &mut report, stop)?;
        let results = settled(input, &wave, results, extras.embargo, &mut |_| {}, stop)?;
        for (index, one) in results.into_iter().enumerate() {
            let Settled {
                mut simulated,
                dropped,
            } = one;
            let document = &wave_documents[index];
            let mut base = labelled_view(
                input,
                document,
                &held[index],
                extras.risk_free_rates,
                &mut simulated,
            )?;
            base.metrics.labels.extend(dropped.and_then(label_of));
            base.metrics.trades_dropped = dropped;
            let kept = record(input, document, &simulated)?;
            write_trial(wave_trials[index].folder, &simulated, &kept, &base)?;
            let days_total = simulated.days.len() as u32;
            let traded = simulated
                .days
                .iter()
                .filter(|day| day.status == DayStatus::Traded);
            let summary = RunSummary {
                archive_days: archive_days(input.store.is_some(), &simulated.days),
                days_total,
                days_traded: traded.count() as u32,
                refused_candles: refused_candles(&simulated.left_out),
                left_out: simulated.left_out,
                metrics: base.metrics,
                rows: simulated.rows,
                unknown_charges: simulated.unknown_charges,
                largest_day: simulated.largest_day,
                days_opened_cold: simulated.days_opened_cold,
            };
            done(finished + index, &summary);
        }
        finished += wave_documents.len();
        progress(&TrialProgress {
            trials_done: finished,
            trials_running: 0,
            trials_total: total,
            days_done: days.0,
            days_total: days.1,
        });
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/sweep_reads.rs"]
mod sweep_reads;
#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/trials.rs"]
mod tests;
