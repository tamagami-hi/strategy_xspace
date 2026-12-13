use super::candle::{CandleRun, sale_ticks};
use super::candle_refusals::refuse_document;
use super::candle_run::{CandleRan, candle_timeframe, finished, path_source, refused_at_timeframe};
use super::candle_stock::Walker;
use super::days::Wave;
use super::expressions::named_sources;
pub use super::hybrid_days::Prefer;
use super::hybrid_days::{HybridSource, hybrid_days};
use super::input::{Accepted, Extras, FillModel, Progress, RunError, RunInput, RunSummary};
use super::run::{applied, backtestable, checked};
use super::run_source::run_source;
use super::vix::VixSource;
use super::walk::{CandleDays, Feed, walk_wave};
use crate::catalogue::object::Catalogue;
use crate::clock::Clock;
use crate::results::daily::{DailyRow, DataSource};
use crate::spec::document::{Document, Underlying};
use crate::spec::expr_texts::programs;
use crate::spec::series::DataMode;
use std::sync::atomic::AtomicBool;
use time::Date;

const REMEMBERS: &str = "a hybrid run walks each second of an archive day and four frames of each candle of a candle day, so an expression that remembers earlier samples (an indicator, a cross, a lag, a lookback, a VWAP, a spike, a bar, an opening range or an earlier day's value) would be worked on two different clocks, and how it carries across a change of source is not settled; a hybrid run takes expressions of the present sample only";

#[derive(Debug, Clone, Copy)]
pub struct HybridRun<'a> {
    pub candles: CandleRun<'a>,
    pub candle_catalogue: &'a Catalogue,
    pub prefer: Prefer,
}

pub fn refused_in_hybrid(document: &Document) -> Option<String> {
    if let Underlying::Stock { symbol } = &document.underlying {
        return Some(format!(
            "a hybrid run walks an index's option chain in the archive and in its candles; a stock strategy ({symbol}) runs per_second or ohlc"
        ));
    }
    programs(document)
        .iter()
        .any(|program| program.remembers())
        .then(|| REMEMBERS.to_string())
}

pub fn run_hybrid(
    input: &RunInput<'_>,
    hybrid: &HybridRun<'_>,
    extras: &Extras<'_>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<RunSummary, RunError> {
    let document = refused(input, hybrid, extras.accepted)?;
    let applied = applied(&document);
    let candles = &hybrid.candles;
    let source = path_source(input, &applied, candles)?;
    let split = hybrid_days(
        input,
        (&applied, hybrid.prefer),
        (&source, candles.root),
        stop,
    )?;
    let run_dates = split.days.run_dates();
    let seconds: Vec<Date> = run_dates
        .iter()
        .filter(|date| !split.on_candles.contains(date))
        .copied()
        .collect();
    let ticks = sale_ticks(candles, &applied, &run_dates)?;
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
            super::matrix::trades_options(&applied),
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
        keep_equity: true,
        entries_end: &[],
        ticks: ticks.as_ref(),
    };
    let simulated = walk_wave(input, &wave, feed, progress, stop)?.swap_remove(0);
    let ran = CandleRan {
        document,
        applied,
        source: Walker::Index(source),
        simulated,
        survey: split.survey,
    };
    finished(
        input,
        candles,
        extras.risk_free_rates,
        ran,
        (None, Some(hybrid.prefer)),
    )
}

fn refused(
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
    if let Some(refusal) = refused_in_hybrid(&document) {
        return Err(RunError::Unsupported(refusal));
    }
    refuse_document(&document, &hybrid.candles, fields.bar_timeframe)?;
    if let Some(refusal) = refused_at_timeframe(&document, fields.bar_timeframe) {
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
