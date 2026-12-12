use super::candle::{CandleRun, Profile, Survey, candle_days, survey};
use super::candle_fills::fill_candles;
use super::days::{Simulated, Wave};
use super::input::{Accepted, Extras, Progress, RunError, RunInput, RunSummary};
use super::record::{CandlesRecord, INSTRUMENTS_FILE, InstrumentRecord, Instruments, RunRecord};
use super::run::{applied, backtestable, checked, labelled_view, record};
use super::session::traded_underlying;
use super::vix::VixSource;
use super::walk::{Feed, walk_wave};
use super::write::write_run;
use crate::candles::names::Timeframe;
use crate::candles::path_source::PathSource;
use crate::clock::Clock;
use crate::expr::{ExtraColumn, Program};

use crate::registry::minutes::Pricing;
use crate::registry::table::Registry;
use crate::results::candles::CANDLE_FILLS_FILE;
use crate::results::json::write_json;
use crate::spec::breakout::range_days;
use crate::spec::document::{Document, Instrument, StrategyType, Underlying};
use crate::spec::expr_texts::programs;
use crate::spec::series::{BarTimeframe, DataMode};
use crate::tables::RiskFreeRateRow;
use std::collections::BTreeSet;
use std::sync::atomic::AtomicBool;

const LATER: &str = "waits on C1's later tasks";
const MINUTE_VWAP: &str = "VWAP worked from minute candles: each minute's close weighed by its traded volume, seen from its closing frame";

pub fn run_on_candles(
    input: &RunInput<'_>,
    candles: &CandleRun<'_>,
    extras: &Extras<'_>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<RunSummary, RunError> {
    let document = refused(input, candles, extras.accepted)?;
    let ran = simulated(input, document, candles, extras, progress, stop)?;
    finished(input, candles, extras.risk_free_rates, ran, None)
}

pub(super) struct CandleRan {
    pub(super) document: Document,
    applied: Document,
    source: PathSource,
    pub(super) simulated: Simulated,
    survey: Survey,
}

pub(super) fn refused(
    input: &RunInput<'_>,
    candles: &CandleRun<'_>,
    accepted: Accepted,
) -> Result<Document, RunError> {
    refuse_mode(input, candles)?;
    let document = checked(input, accepted)?;
    refuse_document(&document, candles)?;
    if let Some(refusal) = refused_at_timeframe(&document, input.fields.bar_timeframe) {
        return Err(unsupported(refusal));
    }
    backtestable(input, &document)?;
    Ok(document)
}

pub(super) fn simulated(
    input: &RunInput<'_>,
    document: Document,
    candles: &CandleRun<'_>,
    extras: &Extras<'_>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<CandleRan, RunError> {
    let applied = applied(&document);
    let source = path_source(
        &applied,
        candles,
        candle_timeframe(input.fields.bar_timeframe)?,
    )?;
    let (simulated, survey) =
        simulate_on_candles(input, &applied, &source, candles, extras, stop, progress)?;
    Ok(CandleRan {
        document,
        applied,
        source,
        simulated,
        survey,
    })
}

pub(super) fn finished(
    input: &RunInput<'_>,
    candles: &CandleRun<'_>,
    rates: &[RiskFreeRateRow],
    ran: CandleRan,
    dropped: Option<usize>,
) -> Result<RunSummary, RunError> {
    let CandleRan {
        document,
        applied,
        source,
        mut simulated,
        survey,
    } = ran;
    let mut base = labelled_view(input, &document, &applied, rates, &mut simulated)?;
    base.metrics
        .labels
        .push(label(candles, source.grid().bar_seconds()));
    if reads_vwap(&applied) {
        base.metrics.labels.push(MINUTE_VWAP.to_string());
    }
    base.metrics.trades_dropped = dropped;
    let record = RunRecord {
        candles: Some(CandlesRecord {
            path: candles.path.name().to_string(),
            slippage_paise: candles.slippage_paise,
            iv: candles.iv.map(|form| form.name().to_string()),
        }),
        chain_expiries: Some(
            survey
                .expiries
                .iter()
                .map(|(date, expiry)| (date.to_string(), expiry.to_string()))
                .collect(),
        ),
        ..record(input, &document, &simulated)?
    };
    write_run(input.folder, &simulated, &record, &base)?;
    let carried = instruments(&simulated, &survey.registry);
    write_json(&input.folder.join(INSTRUMENTS_FILE), &carried)?;
    let filled = fill_candles(
        &source,
        &survey.registry,
        &simulated.fills,
        &simulated.events,
    );
    write_json(&input.folder.join(CANDLE_FILLS_FILE), &filled)?;
    Ok(RunSummary {
        days_total: record.days_total,
        days_traded: record.days_traded,
        left_out: simulated.left_out,
        metrics: base.metrics,
        rows: simulated.rows,
        unknown_charges: simulated.unknown_charges,
        largest_day: simulated.largest_day,
    })
}

fn path_source(
    document: &Document,
    candles: &CandleRun<'_>,
    timeframe: Timeframe,
) -> Result<PathSource, RunError> {
    let underlying = traded_underlying(document)?.0;
    let source = PathSource::new(candles.root.to_path_buf(), underlying, candles.path)
        .map_err(|unclassified| RunError::Unsupported(unclassified.to_string()))?;
    Ok(source
        .at(timeframe)
        .with_iv(candles.iv)
        .with_minutes(reads_vwap(document)))
}

pub fn candle_timeframe(bar: Option<BarTimeframe>) -> Result<Timeframe, RunError> {
    let named = bar.map_or("none", BarTimeframe::name);
    bar.and_then(Timeframe::of_bar).ok_or_else(|| {
        unsupported(format!(
            "an ohlc run reads a minute folder of candles; bar_timeframe {named} names none (FYERS keeps 1d candles one file per instrument, which no run reads)"
        ))
    })
}

pub fn refused_at_timeframe(document: &Document, bar: Option<BarTimeframe>) -> Option<String> {
    if bar == Some(BarTimeframe::M1) {
        return None;
    }
    let named = bar.map_or("none", BarTimeframe::name);
    let compiled = programs(document);
    if compiled
        .iter()
        .any(|program| !program.minute_reads().is_empty())
    {
        return Some(format!(
            "spike() counts one-minute candles, which a {named} ohlc run does not walk"
        ));
    }
    reads_vwap(document).then(|| {
        format!("a VWAP is worked from one-minute candles, which a {named} ohlc run does not walk")
    })
}

fn reads_vwap(document: &Document) -> bool {
    programs(document).iter().any(|program| {
        !program.straddle_vwaps().is_empty()
            || program.extra_columns().contains(&ExtraColumn::Volume)
    })
}

fn simulate_on_candles(
    input: &RunInput<'_>,
    document: &Document,
    source: &PathSource,
    candles: &CandleRun<'_>,
    extras: &Extras<'_>,
    stop: &AtomicBool,
    progress: &mut dyn FnMut(&Progress),
) -> Result<(Simulated, Survey), RunError> {
    let underlying = source.underlying();
    let fields = input.fields;
    let range = (fields.date_from, fields.date_to);
    let days = candle_days(candles.root, underlying, source.timeframe(), range)?;
    let reads = minute_reads(document);
    let profile = (!reads.is_empty()).then_some(Profile {
        reads: &reads,
        pricing: Pricing {
            rates: extras.risk_free_rates,
            sessions: input.tables.sessions,
        },
    });
    let surveyed = survey(source, &days, profile, stop)?;
    let own = RunInput {
        registry: &surveyed.registry,
        ..*input
    };
    let wave = Wave {
        documents: std::slice::from_ref(document),
        in_run: None,
        risk_free_rates: extras.risk_free_rates,
        market_rows: extras.market_rows,
        minute_rows: &surveyed.minute_rows,
        threads: 1,
        keep_equity: true,
        entries_end: &[],
    };
    let feed = Feed {
        clock: Clock::new(source.clone(), days.run_dates()),
        vix: VixSource::Own,
        named: Vec::new(),
        model: fields.fill_model.on_candles(candles.slippage_paise)?,
        days,
    };
    let mut simulated = walk_wave(&own, &wave, feed, progress, stop)?;
    Ok((simulated.swap_remove(0), surveyed))
}

fn minute_reads(document: &Document) -> Vec<(crate::expr::MinuteSeries, usize)> {
    let reads: BTreeSet<_> = programs(document)
        .iter()
        .flat_map(Program::minute_reads)
        .collect();
    reads.into_iter().collect()
}

fn refuse_mode(input: &RunInput<'_>, candles: &CandleRun<'_>) -> Result<(), RunError> {
    let fields = &input.fields;
    if fields.data_mode != DataMode::Ohlc {
        return Err(unsupported(format!(
            "a {} run reads no candle walk; it {LATER}",
            fields.data_mode.name()
        )));
    }
    candle_timeframe(fields.bar_timeframe)?;
    if fields.fill_delay_seconds.is_some_and(|delay| delay != 0) {
        return Err(unsupported(
            "next_bar_open takes no fill delay but 0: the next frame is its delay".to_string(),
        ));
    }
    fields.fill_model.on_candles(candles.slippage_paise)?;
    Ok(())
}

fn refuse_document(document: &Document, candles: &CandleRun<'_>) -> Result<(), RunError> {
    if let Underlying::Stock { symbol } = &document.underlying {
        return Err(unsupported(format!(
            "a stock strategy ({symbol}) on candles {LATER}"
        )));
    }
    if document.strategy_type != StrategyType::Intraday {
        return Err(unsupported(format!(
            "an ohlc run is intraday; a BTST or positional strategy {LATER}"
        )));
    }
    if document
        .every_leg()
        .any(|leg| !matches!(leg.instrument, Instrument::Option { .. }))
    {
        return Err(unsupported(format!(
            "a future or equity leg on candles {LATER}"
        )));
    }
    if range_days(document).is_some() {
        return Err(unsupported(format!(
            "a breakout over earlier days' range on candles {LATER}"
        )));
    }
    let compiled = programs(document);
    if compiled
        .iter()
        .any(|program| !program.previous_days().is_empty() || !program.bar_feeds().is_empty())
    {
        return Err(unsupported(format!(
            "an earlier day's value on candles {LATER}"
        )));
    }
    let named_vix = compiled
        .iter()
        .flat_map(|program| program.vix_origins().to_vec())
        .chain(document.filters.vix.as_ref().map(|vix| vix.origin.clone()))
        .flatten()
        .any(|origin| origin != super::matrix::name(document));
    if named_vix {
        return Err(unsupported(
            "an ohlc run reads India VIX from its own chain file's candles, not another's"
                .to_string(),
        ));
    }
    if candles.iv.is_none() && compiled.iter().any(Program::reads_atm_iv) {
        return Err(unsupported(
            "the document reads atm_iv, so the run needs candles.iv: fyers, black76 or black76_frames"
                .to_string(),
        ));
    }
    Ok(())
}

fn unsupported(message: String) -> RunError {
    RunError::Unsupported(message)
}

fn label(candles: &CandleRun<'_>, bar_seconds: u64) -> String {
    let paise = candles.slippage_paise;
    let iv = candles.iv.map_or("not read", |form| form.name());
    format!(
        "OHLC {}m (FYERS): path {}, slippage ₹{}.{:02} per unit a fill, IV {iv}; fills approximate (no quotes)",
        bar_seconds / 60,
        candles.path.name(),
        paise / 100,
        paise % 100
    )
}

fn instruments(simulated: &Simulated, registry: &Registry) -> Instruments {
    let carried: BTreeSet<u32> = simulated
        .fills
        .iter()
        .map(|fill| fill.security_id)
        .chain(
            simulated
                .events
                .iter()
                .filter_map(|event| event.security_id),
        )
        .collect();
    Instruments {
        instruments: carried
            .into_iter()
            .filter_map(|id| {
                let key = registry.key(id)?;
                Some(InstrumentRecord {
                    id,
                    key: key.spelling(),
                })
            })
            .collect(),
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc.rs"]
mod ohlc_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_refusals.rs"]
mod refusal_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_files.rs"]
mod file_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_entries.rs"]
mod entry_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_crossing.rs"]
mod crossing_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_vwap.rs"]
mod vwap_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_bars.rs"]
mod bar_tests;
