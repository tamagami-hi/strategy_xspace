use super::candle::CandleRun;
use super::candle_refusals::refuse_document;
use super::candle_run::candle_timeframe;
use super::candle_trials::Told;
use super::daily::refused_in_hybrid;
use super::groups::{Walking, grouped_by, walk_alone, walk_trials};
pub use super::hybrid_days::Prefer;
use super::hybrid_walk::{hybrid_key, prepared};
use super::input::{Accepted, Extras, Progress, RunError, RunInput, RunSummary};
use super::run::{applied, backtestable, checked};
use super::stood_in::{StoodIn, catalogue_of_both};
use super::trials::Trial;
use crate::catalogue::object::Catalogue;
use crate::results::daily::{DailyRow, DataSource};
use crate::spec::document::Document;
use crate::spec::series::DataMode;
use std::sync::atomic::AtomicBool;

#[derive(Debug, Clone, Copy)]
pub struct HybridRun<'a> {
    pub candles: CandleRun<'a>,
    pub candle_catalogue: &'a Catalogue,
    pub prefer: Prefer,
}

pub fn run_hybrid(
    input: &RunInput<'_>,
    hybrid: &HybridRun<'_>,
    extras: &Extras<'_>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<RunSummary, RunError> {
    let document = refused(input, hybrid, extras.accepted)?;
    let both = catalogue_of_both(&document, input.catalogue, hybrid.candle_catalogue);
    let input = &over_both(both.as_ref(), input);
    let stood = StoodIn::of(input, &document);
    let input = &StoodIn::over(stood.as_ref(), input);
    let key = hybrid_key(input, hybrid, &applied(&document))?;
    let walking = Walking {
        input,
        candles: &hybrid.candles,
        extras,
        threads: 1,
        stop,
    };
    walk_alone(
        &walking,
        &document,
        |applied| prepared(input, hybrid, extras, (key, applied), stop),
        progress,
    )
}

pub(super) fn over_both<'a>(both: Option<&'a Catalogue>, input: &RunInput<'a>) -> RunInput<'a> {
    RunInput {
        catalogue: both.unwrap_or(input.catalogue),
        ..*input
    }
}

pub(super) fn walk_groups(
    input: &RunInput<'_>,
    hybrid: &HybridRun<'_>,
    extras: &Extras<'_>,
    trials: (&[Document], &[Trial<'_>]),
    threads: usize,
    told: Told<'_>,
    stop: &AtomicBool,
) -> Result<(), RunError> {
    let groups = grouped_by(trials.0, |applied| hybrid_key(input, hybrid, applied))?;
    let walking = Walking {
        input,
        candles: &hybrid.candles,
        extras,
        threads,
        stop,
    };
    walk_trials(
        &walking,
        trials,
        groups,
        |key, applied| prepared(input, hybrid, extras, (key, applied), stop),
        told,
    )
}

pub(super) fn refused(
    input: &RunInput<'_>,
    hybrid: &HybridRun<'_>,
    accepted: Accepted,
) -> Result<Document, RunError> {
    let fields = &input.fields;
    if fields.data_mode != DataMode::Hybrid {
        return Err(RunError::Unsupported(format!(
            "a {} run is not a hybrid run",
            fields.data_mode.name()
        )));
    }
    candle_timeframe(fields.bar_timeframe)?;
    fields.fill_model.per_second(fields.fill_delay_seconds)?;
    let on_candles = RunInput {
        catalogue: hybrid.candle_catalogue,
        ..*input
    };
    let document = checked(input, accepted)
        .or_else(|seconds| checked(&on_candles, accepted).map_err(|_| seconds))?;
    refuse_document(&document, &hybrid.candles, fields.bar_timeframe)?;
    if let Some(refusal) = refused_in_hybrid(&document) {
        return Err(RunError::Unsupported(refusal));
    }
    backtestable(input, &document)
        .or_else(|seconds| backtestable(&on_candles, &document).map_err(|_| seconds))?;
    Ok(document)
}

pub(super) fn hybrid_label(days: &[DailyRow], prefer: Prefer) -> String {
    let count = |source: DataSource| {
        days.iter()
            .filter(|day| day.data_source == Some(source))
            .count()
    };
    let seconds = count(DataSource::Archive) + count(DataSource::Store);
    let minutes = count(DataSource::Candles);
    match prefer {
        Prefer::Seconds => format!(
            "Hybrid: {seconds} days per second from the archive, {minutes} days on FYERS candles where the archive holds no day (ENG-12); each day names its source"
        ),
        Prefer::Minutes => format!(
            "Hybrid, minutes first (PRJ-17): {minutes} days on FYERS candles, {seconds} days per second from the archive where the candles hold no day (ENG-12); each day names its source"
        ),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/hybrid.rs"]
mod tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/hybrid_prefer.rs"]
mod prefer_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/hybrid_memory.rs"]
mod memory_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/hybrid_seam.rs"]
mod seam_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/hybrid_trials.rs"]
mod trial_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/hybrid_stock.rs"]
mod stock_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/hybrid_missing.rs"]
mod missing_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/hybrid_stock_trials.rs"]
mod stock_trial_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/hybrid_ground.rs"]
mod ground;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/hybrid_groups.rs"]
mod group_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/hybrid_apart.rs"]
mod apart_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/group_panics.rs"]
mod panic_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/hybrid_warm.rs"]
mod warm_tests;
