use super::document::{CheckOn, Document};
use super::issue::{Code, Issue, Pointer};
use std::collections::BTreeSet;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BarTimeframe {
    M1,
    M3,
    M5,
    M10,
    M15,
    M30,
    M60,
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

pub const FILL_COLUMNS: [ChainColumn; 5] = [
    ChainColumn::Ltp,
    ChainColumn::Bid,
    ChainColumn::Ask,
    ChainColumn::BidQty,
    ChainColumn::AskQty,
];

pub fn series(document: &Document) -> BTreeSet<Series> {
    let checks = document
        .legs
        .iter()
        .map(|leg| leg.risk.check_on)
        .chain(document.overall_risk.as_ref().map(|risk| risk.check_on));
    checks
        .map(|check| match check {
            CheckOn::Ltp | CheckOn::Touch => Series::Seconds,
        })
        .chain([Series::Seconds])
        .collect()
}

pub fn columns(document: &Document) -> BTreeSet<ChainColumn> {
    let legs = document.legs.len();
    FILL_COLUMNS.into_iter().filter(|_| legs > 0).collect()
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
    issues.extend(check_series(&series(document), mode));
    issues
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
