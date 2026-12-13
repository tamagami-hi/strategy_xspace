use super::candle::CandleRun;
use super::input::RunError;
use crate::expr::{ExtraColumn, FeedKind, Program};
use crate::spec::breakout::range_days;
use crate::spec::document::{Document, Instrument, Underlying};
use crate::spec::expr_texts::programs;
use crate::spec::series::BarTimeframe;

const LATER: &str = "waits on C1's later tasks";

pub(super) fn refuse_document(
    document: &Document,
    candles: &CandleRun<'_>,
    timeframe: Option<BarTimeframe>,
) -> Result<(), RunError> {
    if let Some(refusal) = refused_on_its_underlying(document, timeframe) {
        return Err(unsupported(refusal));
    }
    if range_days(document).is_some() {
        return Err(unsupported(format!(
            "a breakout over earlier days' range on candles {LATER}"
        )));
    }
    let compiled = programs(document);
    if compiled
        .iter()
        .any(|program| !program.previous_days().is_empty() || reads_candles(program))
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

pub fn refused_on_its_underlying(
    document: &Document,
    timeframe: Option<BarTimeframe>,
) -> Option<String> {
    match &document.underlying {
        Underlying::Stock { symbol } => refused_stock(document, symbol, timeframe),
        Underlying::Index { .. } => document
            .every_leg()
            .any(|leg| !matches!(leg.instrument, Instrument::Option { .. }))
            .then(|| format!("an index's future leg on candles {LATER}")),
    }
}

fn refused_stock(
    document: &Document,
    symbol: &str,
    timeframe: Option<BarTimeframe>,
) -> Option<String> {
    let options = document
        .every_leg()
        .any(|leg| matches!(leg.instrument, Instrument::Option { .. }));
    if options {
        return Some(format!(
            "a stock's option leg ({symbol}) on candles {LATER}"
        ));
    }
    if timeframe != Some(BarTimeframe::M1) {
        let named = timeframe.map_or("none", BarTimeframe::name);
        return Some(format!(
            "a stock strategy ({symbol}) on candles reads 1m candles; bar_timeframe {named} builds its bars from an index's chain only"
        ));
    }
    let compiled = programs(document);
    let vwap = compiled.iter().any(|program| {
        !program.straddle_vwaps().is_empty()
            || program.extra_columns().contains(&ExtraColumn::Volume)
    });
    if vwap {
        return Some(format!(
            "a VWAP on a stock strategy ({symbol}) on candles {LATER}"
        ));
    }
    let reads_vix = document.filters.vix.is_some()
        || compiled
            .iter()
            .any(|program| !program.vix_origins().is_empty());
    reads_vix.then(|| format!(
        "India VIX is read from an option chain's candles, which a stock strategy ({symbol}) on its equity and futures does not read"
    ))
}

fn reads_candles(program: &Program) -> bool {
    program
        .bar_feeds()
        .iter()
        .any(|feed| feed.kind == FeedKind::Candle)
}

fn unsupported(message: String) -> RunError {
    RunError::Unsupported(message)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/ohlc_stock_refusals.rs"]
mod tests;
