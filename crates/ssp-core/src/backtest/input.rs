use crate::catalogue::object::{Catalogue, Reason};
use crate::costs::brokerage::Plan;
use crate::metrics::report::Metrics;
use crate::registry::market::MarketRow;
use crate::registry::table::Registry;
use crate::results::ResultsError;
use crate::results::daily::DayStatus;
use crate::results::settings::iso_date;
use crate::results::view::StrategyVersion;
use crate::sim::fill::Model;
use crate::spec::document::Document;
use crate::spec::issue::Issue;
use crate::spec::series::{BarTimeframe, DataMode};
use crate::store::day_source::StoreAccess;
use crate::tables::{ChargeRow, LotSizeRow, RiskFreeRateRow, SessionRow};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::path::Path;
use time::Date;

pub const DAY_BUDGET_BYTES: usize = 160 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FillModel {
    NextTouch,
    SameTouch,
    Ltp,
    NextBarOpen,
}

impl FillModel {
    pub const ALL: [Self; 4] = [
        Self::NextTouch,
        Self::SameTouch,
        Self::Ltp,
        Self::NextBarOpen,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::NextTouch => "next_touch",
            Self::SameTouch => "same_touch",
            Self::Ltp => "ltp",
            Self::NextBarOpen => "next_bar_open",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|model| model.name() == name)
    }

    pub fn per_second(self) -> Result<Model, RunError> {
        match self {
            Self::NextTouch => Ok(Model::NextTouch),
            Self::SameTouch => Ok(Model::SameTouch),
            Self::Ltp => Ok(Model::Ltp),
            Self::NextBarOpen => Err(RunError::Unsupported(
                "the next_bar_open fill model is an ohlc run's, which waits on tickvault's candle files (BAR-4)".to_string(),
            )),
        }
    }

    pub fn optimistic(self) -> bool {
        matches!(self, Self::SameTouch | Self::Ltp)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunFields {
    pub date_from: Date,
    pub date_to: Date,
    pub data_mode: DataMode,
    pub bar_timeframe: Option<BarTimeframe>,
    pub fill_model: FillModel,
    pub capital_paise: Option<i64>,
    pub benchmark_sharpe: Option<f64>,
    pub include_untrusted_days: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Accepted {
    pub dte_filter_not_applied: bool,
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Extras<'a> {
    pub accepted: Accepted,
    pub risk_free_rates: &'a [RiskFreeRateRow],
    pub market_rows: &'a [MarketRow],
    pub embargo: Option<usize>,
}

#[derive(Debug, Clone, Copy)]
pub struct AdminRows<'a> {
    pub sessions: &'a [SessionRow],
    pub lot_sizes: &'a [LotSizeRow],
    pub charges: &'a [ChargeRow],
}

#[derive(Debug, Clone, Copy)]
pub struct RunInput<'a> {
    pub document: &'a Document,
    pub strategy: &'a StrategyVersion,
    pub fields: RunFields,
    pub brokerage: Option<Plan<'a>>,
    pub archive: &'a Path,
    pub registry: &'a Registry,
    pub tables: AdminRows<'a>,
    pub catalogue: &'a Catalogue,
    pub folder: &'a Path,
    pub store: Option<&'a StoreAccess>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    pub days_done: u32,
    pub days_total: u32,
    pub pnl_paise: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftOut {
    #[serde(with = "iso_date")]
    pub date: Date,
    pub status: String,
    pub detail: String,
}

impl LeftOut {
    pub fn new(date: Date, status: DayStatus, detail: impl Into<String>) -> Self {
        Self {
            date,
            status: status.name().to_string(),
            detail: detail.into(),
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RowsUsed {
    pub sessions: BTreeSet<i64>,
    pub charges: BTreeSet<i64>,
    pub brokerage: BTreeSet<i64>,
    pub lot_sizes: BTreeSet<i64>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub risk_free_rates: BTreeSet<i64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunSummary {
    pub days_total: u32,
    pub days_traded: u32,
    pub left_out: Vec<LeftOut>,
    pub metrics: Metrics,
    pub rows: RowsUsed,
    pub unknown_charges: BTreeSet<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum RunError {
    #[error("the strategy cannot run as asked: {}", codes(.0))]
    Invalid(Vec<Issue>),
    #[error("the catalogue cannot back the run: {}", reasons(.0))]
    NotBacktestable(Vec<Reason>),
    #[error("{0}")]
    Unsupported(String),
    #[error("the catalogue was built for {found}, not for the run's {asked}")]
    CatalogueRange { asked: String, found: String },
    #[error("{date}: the day needs {bytes} bytes open, more than the {budget} a day may hold")]
    OverBudget {
        date: Date,
        bytes: usize,
        budget: usize,
    },
    #[error("the archive could not be listed: {0}")]
    Archive(String),
    #[error(transparent)]
    Results(#[from] ResultsError),
    #[error("the run was stopped")]
    Stopped,
}

fn codes(issues: &[Issue]) -> String {
    let named: Vec<String> = issues
        .iter()
        .map(|issue| format!("{} at {}", issue.code, issue.path))
        .collect();
    named.join(", ")
}

fn reasons(reasons: &[Reason]) -> String {
    let named: Vec<&str> = reasons
        .iter()
        .map(|reason| reason.message.as_str())
        .collect();
    named.join("; ")
}
