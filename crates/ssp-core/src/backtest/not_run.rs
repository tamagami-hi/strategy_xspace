use super::candle::candle_days;
use super::candle_refusals::refused_on_its_underlying;
use super::candle_run::candle_timeframe;
use super::candle_stock::{needs_of, stock_candle_dates};
use super::hybrid_stock::listed;
use super::input::{RunError, RunFields};
use super::matrix::{archived_dates, source_kind, trades_options};
use super::session::traded_underlying;
use crate::archive::layout::{MatrixKind, list_chain_days};
use crate::candles::calendar::{CandleDate, chain_days_at, stock_days};
use crate::candles::names::Timeframe;
use crate::candles::stock_source::StockNeeds;
use crate::spec::document::{Document, Underlying};
use crate::spec::series::DataMode;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;
use time::Date;

pub const DAYS_NOT_RUN_FILE: &str = "days_not_run.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    OnlyCandles,
    OnlyArchive,
    OtherInstruments,
    Unread,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NotRun {
    pub reason: Reason,
    pub detail: String,
    pub dates: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Folders<'a> {
    pub archive: &'a Path,
    pub candles: Option<&'a Path>,
}

#[derive(Debug, Default)]
struct Held {
    walked: BTreeSet<Date>,
    traded: BTreeSet<Date>,
    others: Vec<CandleDate>,
}

impl NotRun {
    fn of(reason: Reason, detail: String, dates: impl Iterator<Item = Date>) -> Option<Self> {
        let dates: Vec<String> = dates.map(|date| date.to_string()).collect();
        (!dates.is_empty()).then_some(Self {
            reason,
            detail,
            dates,
        })
    }
}

pub fn days_not_run(document: &Document, fields: &RunFields, folders: Folders<'_>) -> Vec<NotRun> {
    named(document, fields, folders).unwrap_or_else(|error| {
        vec![NotRun {
            reason: Reason::Unread,
            detail: format!("the days this run does not read could not be listed: {error}"),
            dates: Vec::new(),
        }]
    })
}

fn named(
    document: &Document,
    fields: &RunFields,
    folders: Folders<'_>,
) -> Result<Vec<NotRun>, RunError> {
    let archive = on_archive(document, folders.archive)?;
    let candles = match folders.candles {
        Some(root) => on_candles(document, fields, root)?,
        None => Held::default(),
    };
    let in_range = |date: &Date| (fields.date_from..=fields.date_to).contains(date);
    let missing = |held: &BTreeSet<Date>, walked: &BTreeSet<Date>| -> Vec<Date> {
        let lacking = held.difference(walked).copied();
        lacking.filter(in_range).collect()
    };
    let mode = fields.data_mode;
    let only_candles = match mode {
        DataMode::PerSecond => missing(&candles.traded, &archive.walked),
        DataMode::Ohlc | DataMode::Hybrid => Vec::new(),
    };
    let only_archive = match mode {
        DataMode::Ohlc => missing(&archive.traded, &candles.walked),
        DataMode::PerSecond | DataMode::Hybrid => Vec::new(),
    };
    let runs_elsewhere = match mode {
        DataMode::Hybrid => &archive.walked,
        DataMode::PerSecond | DataMode::Ohlc => &archive.traded,
    };
    let others: Vec<&CandleDate> = candles
        .others
        .iter()
        .filter(|day| mode != DataMode::PerSecond && in_range(&day.date))
        .filter(|day| !runs_elsewhere.contains(&day.date))
        .collect();
    let named = [
        NotRun::of(
            Reason::OnlyCandles,
            "only the minute candles hold these days; this run reads the archive's seconds alone"
                .to_string(),
            only_candles.into_iter(),
        ),
        NotRun::of(
            Reason::OnlyArchive,
            "only the archive holds these days, per second; this run reads minute candles alone"
                .to_string(),
            only_archive.into_iter(),
        ),
        NotRun::of(
            Reason::OtherInstruments,
            other_instruments(document, &others),
            others.iter().map(|day| day.date),
        ),
    ];
    Ok(named.into_iter().flatten().collect())
}

fn on_archive(document: &Document, archive: &Path) -> Result<Held, RunError> {
    let walked = match source_kind(document) {
        Some(kind) if !trades_options(document) => match listed(archive, Some(kind))?.is_empty() {
            true => BTreeSet::new(),
            false => archived_dates(archive, kind)?,
        },
        _ => listed(archive, None)?,
    };
    let traded = match &document.underlying {
        Underlying::Stock { .. } if trades_options(document) => BTreeSet::new(),
        Underlying::Stock { .. } => listed(archive, Some(MatrixKind::Stocks))?,
        Underlying::Index { .. } => index_days(document, archive)?,
    };
    Ok(Held {
        walked,
        traded,
        others: Vec::new(),
    })
}

fn index_days(document: &Document, archive: &Path) -> Result<BTreeSet<Date>, RunError> {
    let (underlying, _) = traded_underlying(document)?;
    match list_chain_days(archive, Some(underlying)) {
        Ok(listing) => Ok(listing.days.into_iter().map(|day| day.date).collect()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(error) => Err(RunError::Archive(error.to_string())),
    }
}

fn on_candles(document: &Document, fields: &RunFields, root: &Path) -> Result<Held, RunError> {
    if refused_on_its_underlying(document).is_some() {
        return Ok(Held::default());
    }
    let timeframe = match fields.bar_timeframe {
        Some(bar) => candle_timeframe(Some(bar))?,
        None => Timeframe::MINUTE,
    };
    let unlisted =
        |error: crate::candles::calendar::Unclassified| RunError::Unsupported(error.to_string());
    match &document.underlying {
        Underlying::Stock { symbol } => {
            let traded = stock_candle_dates(root, document, symbol)?;
            let every = stock_days(root, symbol).map_err(unlisted)?.days.into_iter();
            Ok(Held {
                walked: traded.clone(),
                others: every.filter(|day| !traded.contains(&day.date)).collect(),
                traded,
            })
        }
        Underlying::Index { name } => {
            let (underlying, _) = traded_underlying(document)?;
            let range = (fields.date_from, fields.date_to);
            let held = chain_days_at(root, name, timeframe).map_err(unlisted)?;
            Ok(Held {
                walked: candle_days(root, underlying, timeframe, range)?.dates,
                traded: held.into_keys().collect(),
                others: Vec::new(),
            })
        }
    }
}

fn other_instruments(document: &Document, days: &[&CandleDate]) -> String {
    let StockNeeds {
        equity,
        futures,
        options,
    } = needs_of(document);
    let kinds = |wanted: [bool; 3]| -> String {
        let names = ["cash", "futures", "options"].into_iter().zip(wanted);
        let named: Vec<&str> = names
            .filter(|(_, wanted)| *wanted)
            .map(|(name, _)| name)
            .collect();
        named.join(" and ")
    };
    let held = kinds([
        days.iter().any(|day| day.spot),
        days.iter().any(|day| day.futures),
        days.iter().any(|day| day.chain),
    ]);
    let traded = kinds([equity, futures, options]);
    format!(
        "the minute candles of these days hold only its {held}, and the strategy trades its {traded}"
    )
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/backtest/not_run.rs"]
mod tests;
