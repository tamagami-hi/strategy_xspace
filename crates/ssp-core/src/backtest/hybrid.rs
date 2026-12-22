use super::candle::{CandleRun, Profile, sale_ticks};
use super::candle_refusals::refuse_document;
use super::candle_run::{CandleRan, TrialRan, candle_timeframe, finished, minute_reads};
use super::candle_sources::path_source;
use super::candle_stock::{Walker, stock_walker};
use super::daily::refused_in_hybrid;
use super::days::Wave;
use super::expressions::named_sources;
pub use super::hybrid_days::Prefer;
use super::hybrid_days::{HybridSource, Split, hybrid_days};
use super::hybrid_stock::stock_hybrid_days;
use super::input::{Accepted, Extras, FillModel, Progress, RunError, RunInput, RunSummary};
use super::run::{applied, backtestable, checked};
use super::run_source::run_source;
use super::vix::VixSource;
use super::walk::{CandleDays, Feed, walk_wave};
use crate::catalogue::object::Catalogue;
use crate::clock::Clock;
use crate::market_table::minutes::Pricing;
use crate::results::daily::{DailyRow, DataSource};
use crate::spec::document::{Document, Underlying};
use crate::spec::series::DataMode;
use std::sync::atomic::AtomicBool;
use time::Date;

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
    let ran = simulated(input, (document, None), hybrid, extras, progress, stop)?;
    hybrid_finished(input, hybrid, extras, ran, None)
}

pub(super) fn hybrid_finished(
    input: &RunInput<'_>,
    hybrid: &HybridRun<'_>,
    extras: &Extras<'_>,
    ran: CandleRan,
    dropped: Option<usize>,
) -> Result<RunSummary, RunError> {
    let prefer = Some(hybrid.prefer);
    let CandleRan {
        document,
        applied,
        source,
        simulated,
        survey,
    } = ran;
    let trial = TrialRan {
        document,
        applied,
        simulated,
        daily: None,
    };
    finished(
        input,
        &hybrid.candles,
        extras.risk_free_rates,
        (&source, &survey),
        trial,
        (dropped, prefer),
    )
}

pub(super) fn simulated(
    input: &RunInput<'_>,
    (document, entries_end): (Document, Option<u64>),
    hybrid: &HybridRun<'_>,
    extras: &Extras<'_>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<CandleRan, RunError> {
    let applied = applied(&document);
    let candles = &hybrid.candles;
    let (source, mut split) = walked(input, &applied, hybrid, extras, stop)?;
    let run_dates = split.days.run_dates();
    let seconds: Vec<Date> = run_dates
        .iter()
        .filter(|date| !split.on_candles.contains(date))
        .copied()
        .collect();
    let ticks = sale_ticks(candles, &applied, &run_dates, input.tables.ticks)?;
    let documents = std::slice::from_ref(&applied);
    let origin = applied
        .filters
        .vix
        .as_ref()
        .and_then(|vix| vix.origin.as_deref());
    let walking = HybridSource {
        seconds: run_source(input, documents)?,
        candles: source.clone(),
        on_candles: split.on_candles.clone(),
    };
    let feed = Feed {
        clock: Clock::new(walking, run_dates),
        vix: VixSource::new(
            input.archive,
            input.store,
            super::matrix::name(&applied),
            origin,
            &seconds,
            super::vix::vix_from_own_day(&applied),
        ),
        named: named_sources(input, documents, origin, &seconds),
        model: input
            .fields
            .fill_model
            .per_second(input.fields.fill_delay_seconds)?,
        candle: Some(CandleDays {
            dates: split.on_candles,
            model: FillModel::NextBarOpen.on_candles(candles.slippage_paise)?,
            fallbacks: split.fallbacks,
            minute_rows: std::mem::take(&mut split.survey.minute_rows),
        }),
        days: split.days,
    };
    let wave = Wave {
        documents,
        in_run: None,
        risk_free_rates: extras.risk_free_rates,
        market_rows: extras.market_rows,
        minute_rows: extras.minute_rows,
        threads: 1,
        keep: super::days::Keep::RUN,
        entries_end: std::slice::from_ref(&entries_end),
        ticks: ticks.as_ref(),
        prepared: None,
        daily: None,
    };
    let simulated = walk_wave(input, &wave, feed, progress, stop)?.swap_remove(0);
    Ok(CandleRan {
        document,
        applied,
        source,
        simulated,
        survey: split.survey,
    })
}

fn walked(
    input: &RunInput<'_>,
    applied: &Document,
    hybrid: &HybridRun<'_>,
    extras: &Extras<'_>,
    stop: &AtomicBool,
) -> Result<(Walker, Split), RunError> {
    let candles = &hybrid.candles;
    if let Underlying::Stock { symbol } = &applied.underlying {
        let source = stock_walker(input, (applied, symbol), candles)?;
        let traded = (applied, symbol.as_str(), hybrid.prefer);
        let split = stock_hybrid_days(input, traded, (&source, candles.root), stop)?;
        return Ok((Walker::Stock(source), split));
    }
    let source = path_source(input, applied, candles)?;
    let reads = minute_reads(applied);
    let profile = (!reads.is_empty()).then_some(Profile {
        reads: &reads,
        pricing: Pricing {
            rates: extras.risk_free_rates,
            sessions: input.tables.sessions,
        },
    });
    let split = hybrid_days(
        input,
        (applied, hybrid.prefer),
        (&source, candles.root, profile),
        stop,
    )?;
    Ok((Walker::Index(source), split))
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
#[path = "../../../../tests/unit/core/backtest/hybrid_stock_trials.rs"]
mod stock_trial_tests;
