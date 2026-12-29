use super::candle::{CandleRun, Survey};
use super::candle_bars::{DayBars, bar_labels, with_bar_events};
use super::candle_refusals::refuse_document;
use super::candle_stock::Walker;
use super::candle_walk::walk_one;
use super::days::Simulated;
use super::hybrid::{Prefer, hybrid_label};
use super::input::{Accepted, Extras, Progress, RunError, RunInput, RunSummary, refused_candles};
use super::record::{CandlesRecord, RunRecord};
use super::run::{backtestable, checked, labelled_view, record};
use super::stood_in::{StoodIn, stand_in_labels};
use super::write::write_run;
use crate::candles::names::Timeframe;
use crate::expr::{ExtraColumn, Program};

use crate::results::candles::{CANDLE_FILLS_FILE, CandleFills};
use crate::results::json::write_json;
use crate::spec::document::Document;
use crate::spec::expr_texts::programs;
use crate::spec::series::{BarTimeframe, DataMode};
use crate::tables::RiskFreeRateRow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::AtomicBool;
use time::Date;

pub(super) const ONE_FRAME: &str =
    "next_bar_open takes no fill delay but 0: the next frame is its delay";
const MINUTE_VWAP: &str = "VWAP worked from minute candles: each minute's close weighed by its traded volume, the first minute with a price by none, seen from its closing frame";

pub fn run_on_candles(
    input: &RunInput<'_>,
    candles: &CandleRun<'_>,
    extras: &Extras<'_>,
    progress: &mut dyn FnMut(&Progress),
    stop: &AtomicBool,
) -> Result<RunSummary, RunError> {
    let document = refused(input, candles, extras.accepted)?;
    let stood = StoodIn::of(input, &document);
    let input = &StoodIn::over(stood.as_ref(), input);
    walk_one(input, candles, extras, &document, progress, stop)
}

pub(super) struct TrialRan {
    pub(super) document: Document,
    pub(super) applied: Document,
    pub(super) simulated: Simulated,
    pub(super) daily: Option<String>,
}

pub(super) fn refused(
    input: &RunInput<'_>,
    candles: &CandleRun<'_>,
    accepted: Accepted,
) -> Result<Document, RunError> {
    refuse_mode(input, candles)?;
    let document = checked(input, accepted)?;
    refuse_document(&document, candles, input.fields.bar_timeframe)?;
    backtestable(input, &document)?;
    Ok(document)
}

pub(super) fn finished(
    input: &RunInput<'_>,
    candles: &CandleRun<'_>,
    rates: &[RiskFreeRateRow],
    (source, survey): (&Walker, &Survey),
    ran: TrialRan,
    (dropped, hybrid): (Option<usize>, Option<Prefer>),
) -> Result<RunSummary, RunError> {
    let TrialRan {
        document,
        applied,
        mut simulated,
        daily,
    } = ran;
    let survey = &survey.without(&simulated.left_out);
    let bar_seconds = source.grid().bar_seconds();
    with_bar_events(&mut simulated.events, bar_seconds / 60, &survey.bars);
    let mut base = labelled_view(input, &document, &applied, rates, &mut simulated)?;
    base.metrics
        .labels
        .extend(candle_labels(candles, &applied, bar_seconds, &survey.bars));
    base.metrics.labels.extend(daily);
    if let Some(prefer) = hybrid {
        base.metrics
            .labels
            .push(hybrid_label(&simulated.days, prefer));
    }
    base.metrics
        .labels
        .extend(stand_in_labels(input, &document));
    base.metrics.trades_dropped = dropped;
    let shared = record(input, &document, &simulated)?;
    let record = RunRecord {
        candles: Some(CandlesRecord {
            path: candles.path.name().to_string(),
            slippage_paise: candles.slippage_paise,
            iv: candles.iv.map(|form| form.name().to_string()),
            delta: (!candles.delta.reads_fyers()).then(|| candles.delta.name().to_string()),
            entry_iv: candles.entry_iv.map(|form| form.name().to_string()),
        }),
        chain_expiries: source.chain().is_some().then(|| {
            survey
                .expiries
                .iter()
                .map(|(date, expiry)| (date.to_string(), expiry.to_string()))
                .collect()
        }),
        held_decisions: shared.held_decisions.clone().filter(|_| hybrid.is_some()),
        ..shared
    };
    write_run(input.folder, &simulated, &record, &base)?;
    let filled = CandleFills {
        fills: std::mem::take(&mut simulated.candle_fills),
    };
    write_json(&input.folder.join(CANDLE_FILLS_FILE), &filled)?;
    Ok(RunSummary {
        archive_days: super::input::archive_days(input.store.is_some(), &simulated.days),
        days_total: record.days_total,
        days_traded: record.days_traded,
        refused_candles: refused_candles(&simulated.left_out),
        left_out: simulated.left_out,
        metrics: base.metrics,
        rows: simulated.rows,
        unknown_charges: simulated.unknown_charges,
        largest_day: simulated.largest_day,
        days_opened_cold: simulated.days_opened_cold,
    })
}

pub(super) fn candle_labels(
    candles: &CandleRun<'_>,
    applied: &Document,
    bar_seconds: u64,
    bars: &BTreeMap<Date, DayBars>,
) -> Vec<String> {
    let mut labels = vec![label(candles, bar_seconds)];
    labels.extend(bar_labels(bar_seconds / 60, bars));
    if reads_vwap(applied) {
        labels.push(MINUTE_VWAP.to_string());
    }
    labels
}

pub fn candle_timeframe(bar: Option<BarTimeframe>) -> Result<Timeframe, RunError> {
    let named = bar.map_or("none", BarTimeframe::name);
    bar.and_then(Timeframe::of_bar).ok_or_else(|| {
        unsupported(format!(
            "an ohlc run reads a minute folder of candles; bar_timeframe {named} names none (FYERS keeps 1d candles one file per instrument, which no run reads)"
        ))
    })
}

pub fn one_minute_reason(document: &Document) -> Option<&'static str> {
    let compiled = programs(document);
    if compiled
        .iter()
        .any(|program| !program.minute_reads().is_empty())
    {
        return Some("spike() counts one-minute candles");
    }
    reads_vwap(document).then_some("a VWAP is worked from one-minute candles")
}

pub fn refused_at_timeframe(document: &Document, bar: Option<BarTimeframe>) -> Option<String> {
    if bar == Some(BarTimeframe::M1) {
        return None;
    }
    let named = bar.map_or("none", BarTimeframe::name);
    one_minute_reason(document)
        .map(|reason| format!("{reason}, which a {named} ohlc run does not walk"))
}

pub(super) fn reads_vwap(document: &Document) -> bool {
    programs(document).iter().any(Program::weighs_volume)
}

pub(super) fn reads_volume(document: &Document) -> bool {
    programs(document).iter().any(|program| {
        program.weighs_volume() || program.extra_columns().contains(&ExtraColumn::Volume)
    })
}

pub(super) fn minute_reads(document: &Document) -> Vec<(crate::expr::MinuteSeries, usize)> {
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
            "a {} run is not walked on candles alone: run_on_candles walks an ohlc run",
            fields.data_mode.name()
        )));
    }
    candle_timeframe(fields.bar_timeframe)?;
    if fields.fill_delay_seconds.is_some_and(|delay| delay != 0) {
        return Err(unsupported(ONE_FRAME.to_string()));
    }
    fields.fill_model.on_candles(candles.slippage_paise)?;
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

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_holds.rs"]
mod hold_tests;

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_bar_reads.rs"]
mod bar_read_tests;
