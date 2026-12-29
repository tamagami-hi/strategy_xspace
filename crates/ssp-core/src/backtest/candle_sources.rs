use super::candle::CandleRun;
use super::candle_run::{candle_timeframe, minute_reads, reads_volume};
use super::candle_stock::{Walker, stock_walker_on};
use super::groups::{Groups, grouped_by};
use super::input::RunError;
use super::session::traded_underlying;
use super::vix::reads_india_vix_file;
use crate::candles::path_source::PathSource;
use crate::expr::MinuteSeries;
use crate::spec::document::{Document, Underlying};
use crate::spec::series::BarTimeframe;
use crate::tables::SessionRow;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CandleKey {
    pub(super) walker: Walker,
    pub(super) reads: Vec<(MinuteSeries, usize)>,
    options: bool,
}

pub(super) fn path_source_on(
    document: &Document,
    candles: &CandleRun<'_>,
    bar: Option<BarTimeframe>,
    sessions: &[SessionRow],
) -> Result<PathSource, RunError> {
    let timeframe = candle_timeframe(bar)?;
    let underlying = traded_underlying(document)?.0;
    let source = PathSource::new(candles.root.to_path_buf(), underlying, candles.path)
        .map_err(|unclassified| RunError::Unsupported(unclassified.to_string()))?;
    Ok(source
        .at(timeframe)
        .with_sessions(sessions.into())
        .with_iv(candles.iv)
        .with_entry_iv(candles.entry_iv)
        .with_delta(candles.reads_fyers_delta(document))
        .with_minutes(reads_volume(document))
        .with_vix(reads_india_vix_file(document)))
}

pub(super) fn walker_of(
    candles: &CandleRun<'_>,
    applied: &Document,
    (bar, sessions): (Option<BarTimeframe>, &[SessionRow]),
) -> Result<Walker, RunError> {
    match &applied.underlying {
        Underlying::Stock { symbol } => {
            let source = stock_walker_on((applied, symbol), candles, (bar, sessions))?;
            Ok(Walker::Stock(source))
        }
        Underlying::Index { .. } => Ok(Walker::Index(path_source_on(
            applied, candles, bar, sessions,
        )?)),
    }
}

pub(super) fn candle_key(
    candles: &CandleRun<'_>,
    applied: &Document,
    walked: (Option<BarTimeframe>, &[SessionRow]),
) -> Result<CandleKey, RunError> {
    Ok(CandleKey {
        walker: walker_of(candles, applied, walked)?,
        reads: minute_reads(applied),
        options: super::matrix::trades_options(applied),
    })
}

pub(super) fn grouped(
    candles: &CandleRun<'_>,
    documents: &[Document],
    bar: Option<BarTimeframe>,
    sessions: &[SessionRow],
) -> Result<Groups<CandleKey>, RunError> {
    grouped_by(documents, |applied| {
        candle_key(candles, applied, (bar, sessions))
    })
}
