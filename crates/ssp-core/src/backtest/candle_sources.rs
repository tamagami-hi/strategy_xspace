use super::candle::CandleRun;
use super::candle_run::{candle_timeframe, reads_volume};
use super::candle_stock::{Walker, stock_walker_on};
use super::input::{RunError, RunInput};
use super::run::applied;
use super::session::traded_underlying;
use super::vix::reads_india_vix_file;
use crate::candles::path_source::PathSource;
use crate::spec::document::{Document, Underlying};
use crate::spec::series::BarTimeframe;
use crate::tables::SessionRow;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CandleKey {
    pub(super) walker: Walker,
    options: bool,
}

pub(super) fn path_source(
    input: &RunInput<'_>,
    document: &Document,
    candles: &CandleRun<'_>,
) -> Result<PathSource, RunError> {
    path_source_on(
        document,
        candles,
        input.fields.bar_timeframe,
        input.tables.sessions,
    )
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

pub(super) fn grouped(
    candles: &CandleRun<'_>,
    documents: &[Document],
    bar: Option<BarTimeframe>,
    sessions: &[SessionRow],
) -> Result<Vec<(CandleKey, Vec<usize>)>, RunError> {
    let mut groups: Vec<(CandleKey, Vec<usize>)> = Vec::new();
    for (place, document) in documents.iter().enumerate() {
        let applied = applied(document);
        let key = CandleKey {
            walker: walker_of(candles, &applied, (bar, sessions))?,
            options: super::matrix::trades_options(&applied),
        };
        match groups.iter_mut().find(|(held, _)| *held == key) {
            Some((_, places)) => places.push(place),
            None => groups.push((key, vec![place])),
        }
    }
    Ok(groups)
}
