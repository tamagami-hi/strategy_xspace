use super::document::{CheckOn, Document, Entry, Instrument, Underlying};
use super::expr_texts::programs;
use super::issue::{Code, Issue, Pointer};
use super::ohlc::candle_refusals;
use crate::archive::chain::columns::{Column, PriceField, QuantityField};
use crate::expr::{ExtraColumn, SeriesUse, Timeframe};
use crate::view::bars::Timeframe as DerivedTimeframe;
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::BTreeSet;
use std::num::NonZeroU16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DataMode {
    PerSecond,
    Ohlc,
    Hybrid,
}

impl DataMode {
    pub const ALL: [Self; 3] = [Self::PerSecond, Self::Ohlc, Self::Hybrid];

    pub fn name(self) -> &'static str {
        match self {
            Self::PerSecond => "per_second",
            Self::Ohlc => "ohlc",
            Self::Hybrid => "hybrid",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.name() == name)
    }
}

pub type RunData = (DataMode, Option<BarTimeframe>);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, JsonSchema)]
pub enum BarTimeframe {
    #[serde(rename = "1m")]
    M1,
    #[serde(rename = "3m")]
    M3,
    #[serde(rename = "5m")]
    M5,
    #[serde(rename = "10m")]
    M10,
    #[serde(rename = "15m")]
    M15,
    #[serde(rename = "30m")]
    M30,
    #[serde(rename = "60m")]
    M60,
    #[serde(rename = "1d")]
    D1,
}

impl BarTimeframe {
    pub const ALL: [Self; 8] = [
        Self::M1,
        Self::M3,
        Self::M5,
        Self::M10,
        Self::M15,
        Self::M30,
        Self::M60,
        Self::D1,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::M1 => "1m",
            Self::M3 => "3m",
            Self::M5 => "5m",
            Self::M10 => "10m",
            Self::M15 => "15m",
            Self::M30 => "30m",
            Self::M60 => "60m",
            Self::D1 => "1d",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|timeframe| timeframe.name() == name)
    }

    pub const fn derived(self) -> DerivedTimeframe {
        let minutes = match self {
            Self::M1 => NonZeroU16::MIN,
            Self::M3 => NonZeroU16::new(3).unwrap(),
            Self::M5 => NonZeroU16::new(5).unwrap(),
            Self::M10 => NonZeroU16::new(10).unwrap(),
            Self::M15 => NonZeroU16::new(15).unwrap(),
            Self::M30 => NonZeroU16::new(30).unwrap(),
            Self::M60 => NonZeroU16::new(60).unwrap(),
            Self::D1 => return DerivedTimeframe::Session,
        };
        DerivedTimeframe::Minutes(minutes)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Series {
    Seconds,
    Bars(BarTimeframe),
    Candles(BarTimeframe),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ChainColumn {
    Ltp,
    Bid,
    Ask,
    BidQty,
    AskQty,
    Oi,
    Volume,
}

pub fn column_of(column: ChainColumn) -> Column {
    match column {
        ChainColumn::Ltp => Column::Price(PriceField::Ltp),
        ChainColumn::Bid => Column::Price(PriceField::Bid),
        ChainColumn::Ask => Column::Price(PriceField::Ask),
        ChainColumn::BidQty => Column::Quantity(QuantityField::BidQty),
        ChainColumn::AskQty => Column::Quantity(QuantityField::AskQty),
        ChainColumn::Oi => Column::Quantity(QuantityField::Oi),
        ChainColumn::Volume => Column::Quantity(QuantityField::Volume),
    }
}

pub const FILL_COLUMNS: [ChainColumn; 7] = [
    ChainColumn::Ltp,
    ChainColumn::Bid,
    ChainColumn::Ask,
    ChainColumn::BidQty,
    ChainColumn::AskQty,
    ChainColumn::Oi,
    ChainColumn::Volume,
];

pub fn series(document: &Document) -> BTreeSet<Series> {
    check_on_series(document)
        .chain([Series::Seconds])
        .chain(expression_series(document))
        .collect()
}

fn check_on_series(document: &Document) -> impl Iterator<Item = Series> + '_ {
    document
        .every_leg()
        .map(|leg| leg.risk.check_on)
        .chain(document.overall_risk.as_ref().map(|risk| risk.check_on))
        .chain(match &document.entry {
            Entry::RangeBreakout(rule) => Some(rule.check_on),
            _ => None,
        })
        .map(|check| match check {
            CheckOn::Ltp | CheckOn::Touch => Series::Seconds,
            CheckOn::CandleClose { timeframe } => Series::Bars(timeframe),
        })
}

fn run_series(document: &Document, mode: DataMode) -> BTreeSet<Series> {
    if mode != DataMode::Ohlc {
        return series(document);
    }
    let read = expression_series(document)
        .into_iter()
        .filter(|series| !matches!(series, Series::Bars(_)));
    check_on_series(document).chain(read).collect()
}

fn bar_timeframe(timeframe: Timeframe) -> Option<BarTimeframe> {
    let name = match timeframe {
        Timeframe::Minutes(minutes) => format!("{minutes}m"),
        Timeframe::Day => "1d".to_string(),
    };
    BarTimeframe::from_name(&name)
}

fn expression_series(document: &Document) -> Vec<Series> {
    programs(document)
        .iter()
        .flat_map(|program| program.series_uses().to_vec())
        .filter_map(|used| match used {
            SeriesUse::Seconds => Some(Series::Seconds),
            SeriesUse::DerivedBars(timeframe) => bar_timeframe(timeframe).map(Series::Bars),
            SeriesUse::BrokerCandles(timeframe) => bar_timeframe(timeframe).map(Series::Candles),
        })
        .collect()
}

pub fn columns(document: &Document) -> BTreeSet<ChainColumn> {
    let legs = document.every_leg().count();
    let mut columns: BTreeSet<_> = FILL_COLUMNS.into_iter().filter(|_| legs > 0).collect();
    if series(document)
        .iter()
        .any(|series| matches!(series, Series::Bars(_)))
    {
        columns.insert(ChainColumn::Volume);
    }
    for program in programs(document) {
        columns.extend(program.extra_columns().iter().map(|column| match column {
            ExtraColumn::Oi => ChainColumn::Oi,
            ExtraColumn::Volume => ChainColumn::Volume,
        }));
    }
    columns
}

pub fn check_run(
    document: &Document,
    mode: DataMode,
    timeframe: Option<BarTimeframe>,
) -> Vec<Issue> {
    let mut issues = Vec::new();
    let root = Pointer::root();
    match (mode, timeframe) {
        (DataMode::PerSecond, Some(found)) => issues.push(Issue::new(
            Code::BarTimeframe,
            &root.key("bar_timeframe"),
            format!(
                "a per_second run takes no bar_timeframe, found {}",
                found.name()
            ),
        )),
        (DataMode::Ohlc | DataMode::Hybrid, None) => issues.push(Issue::new(
            Code::BarTimeframe,
            &root.key("bar_timeframe"),
            format!("an {} run needs its bar_timeframe", mode.name()),
        )),
        _ => {}
    }
    issues.extend(decision_bars(document, mode, timeframe));
    issues.extend(check_series(&run_series(document, mode), mode));
    match mode {
        DataMode::Ohlc => issues.extend(candle_refusals(document, timeframe)),
        DataMode::PerSecond => {
            issues.extend(stock_options(document));
            issues.extend(stock_regimes(document));
        }
        DataMode::Hybrid => {
            issues.extend(stock_options(document));
            issues.extend(candle_refusals(document, timeframe));
        }
    }
    issues
}

fn decision_bars(
    document: &Document,
    mode: DataMode,
    timeframe: Option<BarTimeframe>,
) -> Option<Issue> {
    let bars = document.timing.decide_on_bars?.bar();
    let run = timeframe.filter(|_| mode != DataMode::PerSecond)?;
    (run != bars).then(|| {
        Issue::new(
            Code::BarTimeframe,
            &Pointer::root().key("timing").key("decide_on_bars"),
            format!(
                "a strategy deciding on {} bars runs on candles only at bar_timeframe {}, not {}",
                bars.name(),
                bars.name(),
                run.name()
            ),
        )
    })
}

fn stock_options(document: &Document) -> Vec<Issue> {
    if !matches!(document.underlying, Underlying::Stock { .. }) {
        return Vec::new();
    }
    let legs = document.legs.iter().map(|leg| ("legs", leg));
    let lazy = document.lazy_legs.iter().map(|leg| ("lazy_legs", leg));
    legs.enumerate()
        .chain(lazy.enumerate())
        .filter(|(_, (_, leg))| matches!(leg.instrument, Instrument::Option { .. }))
        .map(|(index, (list, _))| {
            Issue::new(
                Code::StockOption,
                &Pointer::root().key(list).index(index).key("instrument"),
                "the archive holds no stock options; a stock's options run on candles (data_mode ohlc)",
            )
        })
        .collect()
}

fn stock_regimes(document: &Document) -> Option<Issue> {
    let regimes = document.filters.regimes.as_ref()?;
    let of_a_stock = matches!(document.underlying, Underlying::Stock { .. });
    (of_a_stock && !regimes.is_empty()).then(|| {
        Issue::new(
            Code::SeriesForMode,
            &Pointer::root().key("filters").key("regimes"),
            "regimes read the archive's daily table, which holds an index's days and no stock's",
        )
    })
}

pub fn check_series(series: &BTreeSet<Series>, mode: DataMode) -> Vec<Issue> {
    series
        .iter()
        .filter_map(|series| match (series, mode) {
            (Series::Bars(timeframe), DataMode::Ohlc) => Some(format!(
                "bar(…, \"{}\") reads derived bars, which an ohlc run has not",
                timeframe.name()
            )),
            (Series::Candles(timeframe), DataMode::PerSecond) => Some(format!(
                "candles(…, \"{}\") reads broker candles, which a per_second run has not",
                timeframe.name()
            )),
            _ => None,
        })
        .map(|message| {
            Issue::new(
                Code::SeriesForMode,
                &Pointer::root().key("data_mode"),
                message,
            )
        })
        .collect()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/series.rs"]
mod tests;
