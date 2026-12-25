use super::splits::BEFORE_SPLIT;
use crate::candles::error::CandleFileError;
use crate::candles::names::Place;
use crate::candles::path_source::PathDayError;
use crate::catalogue::object::{Catalogue, Reason};
use crate::clock::ClockError;
use crate::costs::brokerage::Plan;
use crate::costs::ticks::TickRow;
use crate::market_table::minutes::MinuteRow;
use crate::market_table::rows::MarketRow;
use crate::metrics::report::Metrics;
use crate::results::ResultsError;
use crate::results::daily::{DailyRow, DataSource, DayStatus};
use crate::results::settings::{SpecialSessions, iso_date};
use crate::results::view::StrategyVersion;
use crate::scan::candles::candle_source;
use crate::sim::fill::Model;
use crate::spec::document::Document;
use crate::spec::issue::Issue;
use crate::spec::series::{BarTimeframe, DataMode};
use crate::splits::{SplitCause, Unscaled};
use crate::store::day_source::StoreAccess;
use crate::tables::{ChargeRow, HolidayRow, LotSizeRow, RiskFreeRateRow, SessionRow};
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

    pub fn own_delay(self) -> u32 {
        match self {
            Self::NextTouch => 1,
            Self::SameTouch | Self::Ltp | Self::NextBarOpen => 0,
        }
    }

    pub fn per_second(self, delay_seconds: Option<u32>) -> Result<Model, RunError> {
        let delay = delay_seconds.unwrap_or(self.own_delay());
        match self {
            Self::NextTouch | Self::SameTouch => Ok(Model::Touch {
                delay_seconds: u64::from(delay),
            }),
            Self::Ltp if delay == 0 => Ok(Model::Ltp),
            Self::Ltp => Err(RunError::Unsupported(
                "the ltp fill model fills at the decision second's LTP; a fill delay is a touch model's (SIM-12)".to_string(),
            )),
            Self::NextBarOpen => Err(RunError::Unsupported(
                "the next_bar_open fill model is an ohlc run's, which waits on tickvault's candle files (BAR-4)".to_string(),
            )),
        }
    }

    pub fn on_candles(self, slippage_paise: u32) -> Result<Model, RunError> {
        match self {
            Self::NextBarOpen => Ok(Model::Candle { slippage_paise }),
            Self::NextTouch | Self::SameTouch | Self::Ltp => Err(RunError::Unsupported(format!(
                "an ohlc run fills by next_bar_open, not {}: candles carry no bid, ask or second to fill at",
                self.name()
            ))),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RunFields {
    pub date_from: Date,
    pub date_to: Date,
    pub data_mode: DataMode,
    pub bar_timeframe: Option<BarTimeframe>,
    pub fill_model: FillModel,
    pub fill_delay_seconds: Option<u32>,
    pub capital_paise: Option<i64>,
    pub benchmark_sharpe: Option<f64>,
    pub include_untrusted_days: bool,
    pub special_sessions: SpecialSessions,
}

impl RunFields {
    pub fn fill_delay(&self) -> u32 {
        self.fill_delay_seconds
            .unwrap_or(self.fill_model.own_delay())
    }

    pub fn optimistic(&self) -> bool {
        match self.fill_model {
            FillModel::Ltp => true,
            FillModel::NextTouch | FillModel::SameTouch => self.fill_delay() == 0,
            FillModel::NextBarOpen => false,
        }
    }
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
    pub minute_rows: &'a [MinuteRow],
    pub embargo: Option<usize>,
}

#[derive(Debug, Clone, Copy)]
pub struct AdminRows<'a> {
    pub sessions: &'a [SessionRow],
    pub lot_sizes: &'a [LotSizeRow],
    pub charges: &'a [ChargeRow],
    pub holidays: &'a [HolidayRow],
    pub ticks: &'a [TickRow],
}

#[derive(Debug, Clone, Copy)]
pub struct RunInput<'a> {
    pub document: &'a Document,
    pub strategy: &'a StrategyVersion,
    pub fields: RunFields,
    pub brokerage: Option<Plan<'a>>,
    pub archive: &'a Path,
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
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        with = "iso_date::option"
    )]
    pub counted_on: Option<Date>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub split: Option<SplitCause>,
    #[serde(skip)]
    pub refused_candle: Option<RefusedCandle>,
}

pub const REFUSED_CANDLE_FILE: &str = "refused_candle_file";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedCandle {
    pub date: Date,
    pub source: String,
    pub error: String,
}

impl RefusedCandle {
    pub fn of(date: Date, file: &str, error: &CandleFileError) -> Option<Self> {
        let place = Place::of_relative(Path::new(file)).ok()?;
        Some(Self {
            date,
            source: candle_source(&place),
            error: error.to_string(),
        })
    }
}

impl LeftOut {
    pub fn new(date: Date, status: DayStatus, detail: impl Into<String>) -> Self {
        Self {
            date,
            status: status.name().to_string(),
            detail: detail.into(),
            counted_on: None,
            split: None,
            refused_candle: None,
        }
    }

    pub fn before_split(date: Date, unscaled: Unscaled) -> Self {
        Self {
            date,
            status: BEFORE_SPLIT.to_string(),
            detail: unscaled.why,
            counted_on: None,
            split: Some(unscaled.cause),
            refused_candle: None,
        }
    }

    fn refused_candle(date: Date, file: &str, error: &CandleFileError) -> Self {
        Self {
            date,
            status: REFUSED_CANDLE_FILE.to_string(),
            detail: format!("{file} is refused: {error}"),
            counted_on: None,
            split: None,
            refused_candle: RefusedCandle::of(date, file, error),
        }
    }

    pub fn of_failed_open(date: Date, error: ClockError) -> Result<Self, RunError> {
        match error {
            ClockError::Stopped => Err(RunError::Stopped),
            ClockError::OverBudget { bytes, budget } => Err(RunError::OverBudget {
                date,
                bytes,
                budget,
            }),
            error if error.is_failure() => Err(RunError::DayFailed {
                date,
                cause: error.to_string(),
            }),
            ClockError::Candles(PathDayError::Refused { file, error }) => {
                Ok(Self::refused_candle(date, &file, &error))
            }
            ClockError::Candles(PathDayError::TwoScales(why)) => Ok(Self::before_split(date, why)),
            ClockError::UntrustedAxis => {
                Ok(Self::new(date, DayStatus::AxisUntrusted, error.to_string()))
            }
            error => Ok(Self::new(date, DayStatus::NoData, error.to_string())),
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
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub special_sessions: BTreeSet<i64>,
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub freeze_quantities: BTreeSet<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct HeldDay {
    #[serde(with = "iso_date")]
    pub date: Date,
    pub bytes: usize,
}

impl HeldDay {
    pub fn larger(found: Option<Self>, date: Date, bytes: usize) -> Option<Self> {
        match found {
            Some(found) if found.bytes >= bytes => Some(found),
            _ => Some(Self { date, bytes }),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RunSummary {
    pub days_total: u32,
    pub days_traded: u32,
    pub left_out: Vec<LeftOut>,
    pub metrics: Metrics,
    pub rows: RowsUsed,
    pub unknown_charges: BTreeSet<String>,
    pub largest_day: Option<HeldDay>,
    pub days_opened_cold: u32,
    pub refused_candles: Vec<RefusedCandle>,
    pub archive_days: Option<u32>,
}

pub fn archive_days(stored: bool, days: &[DailyRow]) -> Option<u32> {
    let read = days
        .iter()
        .filter(|day| day.data_source == Some(DataSource::Archive));
    stored.then(|| read.count() as u32)
}

pub fn refused_candles(left_out: &[LeftOut]) -> Vec<RefusedCandle> {
    left_out
        .iter()
        .filter_map(|out| out.refused_candle.clone())
        .collect()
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
    #[error("{date} could not be opened: {cause}")]
    DayFailed { date: Date, cause: String },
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
