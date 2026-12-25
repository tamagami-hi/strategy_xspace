use super::json::Json;
use super::values::{Clock, ParamOr, ParamValue, Percent, Ratio};
use crate::archive::matrix::columns::Leg as MatrixLeg;
use crate::exchange::UnderlyingKind;
use crate::results::settings::{DayOfWeek, VixFilter, optional_dates};
use schemars::JsonSchema;
use serde::Serialize;
use std::collections::BTreeMap;
use std::sync::Arc;
use time::Date;

mod decision;
mod entry;
mod overall;
mod risk;
mod strikes;

pub use decision::DecisionBars;
pub use entry::{
    Books, BreakoutKind, BreakoutOpen, BreakoutSide, BreakoutSource, Buffer, Entry, EntrySide,
    ExitCondition, ExitScope, MomentumMove, MomentumOn, OneAtATime, OneAtATimePick, RangeBreakout,
    RangeStop,
};
pub use overall::{
    DailyLimits, HybridMode, HybridStopLoss, OverallLevel, OverallRisk, OverallTrailing,
};
pub use risk::{
    BreakevenMode, CheckOn, LegLevel, LegRisk, LevelUnit, LockAndTrail, TimedTrailing, TrailStep,
    TrailToBreakeven, Trailing,
};
pub use strikes::{
    ChainPick, Direction, LegStrike, MAX_STRIKES_AWAY, MIN_PREMIUM, Selection, StrikeRule,
};

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_LEGS: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Document {
    pub schema_version: u32,
    pub name: String,
    pub description: String,
    pub kind: Kind,
    pub underlying: Underlying,
    pub session: Session,
    pub strategy_type: StrategyType,
    pub capital: Capital,
    pub selection_price: SelectionPrice,
    pub on_unresolved_leg: OnUnresolvedLeg,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unfilled_entry_cancel_seconds: Option<ParamOr<u32>>,
    pub parameters: BTreeMap<String, Parameter>,
    pub timing: Timing,
    pub filters: Filters,
    pub legs: Vec<Leg>,
    pub lazy_legs: Vec<Leg>,
    pub leg_settings: LegSettings,
    pub overall_risk: Option<OverallRisk>,
    pub overall_reentry: Option<Reentry>,
    pub entry: Entry,
    pub exit_conditions: Vec<ExitCondition>,
    pub slippage: Slippage,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ruin_level: Option<ParamOr<Ratio>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dte_basis: Option<DteBasis>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub one_at_a_time: Option<OneAtATime>,
    #[serde(skip)]
    pub enum_source: Option<Arc<Json>>,
}

impl Document {
    pub fn every_leg(&self) -> impl Iterator<Item = &Leg> {
        self.legs.iter().chain(&self.lazy_legs)
    }

    pub fn strikes_by_delta(&self) -> bool {
        self.every_leg()
            .any(|leg| leg.strike.as_ref().is_some_and(LegStrike::reads_delta))
    }

    pub fn reads_delta(&self) -> bool {
        self.strikes_by_delta() || self.every_leg().any(|leg| leg.risk.reads_delta())
    }

    pub fn leg_at(&self, index: usize) -> Option<&Leg> {
        self.every_leg().nth(index)
    }

    pub fn dte_basis(&self) -> DteBasis {
        self.dte_basis.unwrap_or(DteBasis::Calendar)
    }

    pub fn lazy_index(&self, id: &str) -> Option<usize> {
        let found = self.lazy_legs.iter().position(|leg| leg.id == id)?;
        Some(self.legs.len() + found)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Builder,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Underlying {
    Index { name: String },
    Stock { symbol: String },
}

impl Underlying {
    pub fn kind(&self) -> UnderlyingKind {
        match self {
            Self::Index { .. } => UnderlyingKind::Index,
            Self::Stock { .. } => UnderlyingKind::Stock,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Session {
    pub start: Clock,
    pub end: Clock,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[schemars(transform = super::schema::holding_ranges)]
pub enum StrategyType {
    Intraday,
    Btst {
        exit_next_day_at: ParamOr<Clock>,
    },
    Positional {
        entry_dte: ParamOr<i16>,
        exit_dte: ParamOr<i16>,
        exit_at: ParamOr<Clock>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Capital {
    pub source: CapitalSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum CapitalSource {
    Run,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum DteBasis {
    Calendar,
    Session,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SelectionPrice {
    Ltp,
    Mid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OnUnresolvedLeg {
    SkipDay,
    SkipLeg,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    pub value: ParamValue,
    pub sweep: Option<Sweep>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(untagged, deny_unknown_fields)]
pub enum Sweep {
    Values {
        values: Vec<ParamValue>,
    },
    Range {
        from: ParamValue,
        to: ParamValue,
        step: ParamValue,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Timing {
    pub entry: EntryTime,
    pub exit_time: Option<ParamOr<Clock>>,
    pub no_reentry_after: Option<ParamOr<Clock>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub decide_on_bars: Option<DecisionBars>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum EntryTime {
    At(ParamOr<Clock>),
    Between([ParamOr<Clock>; 2]),
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Filters {
    pub dte: Option<Vec<i16>>,
    pub weekdays: Option<Vec<DayOfWeek>>,
    pub vix: Option<VixFilter>,
    pub regimes: Option<BTreeMap<String, Vec<String>>>,
    #[serde(serialize_with = "optional_dates::serialize")]
    #[schemars(with = "Option<Vec<String>>")]
    pub excluded_dates: Option<Vec<Date>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Leg {
    pub id: String,
    pub instrument: Instrument,
    pub action: Action,
    pub lots: ParamOr<u32>,
    pub strike: Option<LegStrike>,
    pub risk: LegRisk,
    pub reentry: Option<Reentry>,
    pub momentum: Option<Momentum>,
    pub on_stop_loss: OnEvent,
    pub on_target: OnEvent,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OnEvent {
    pub open_lazy: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Instrument {
    Option { side: OptionSide },
    Future { slot: FutureSlot },
    Equity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FutureSlot {
    Current,
    Mid,
    Far,
}

impl FutureSlot {
    pub(crate) fn leg(self) -> MatrixLeg {
        match self {
            Self::Current => MatrixLeg::FutCurrent,
            Self::Mid => MatrixLeg::FutMid,
            Self::Far => MatrixLeg::FutFar,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Current => "current",
            Self::Mid => "mid",
            Self::Far => "far",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, JsonSchema)]
pub enum OptionSide {
    #[serde(rename = "CE")]
    Ce,
    #[serde(rename = "PE")]
    Pe,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Action {
    Buy,
    Sell,
}

impl Action {
    pub fn opposite(self) -> Self {
        match self {
            Self::Buy => Self::Sell,
            Self::Sell => Self::Buy,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Reentry {
    pub on: ReentryOn,
    #[serde(rename = "type")]
    pub kind: ReentryKind,
    pub max_count: ParamOr<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReentryOn {
    StopLoss,
    Target,
    Both,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReentryKind {
    ReAsap,
    ReAsapReverse,
    ReCost,
    ReCostReverse,
    ReMomentum,
    ReMomentumReverse,
}

impl ReentryKind {
    pub fn reverses(self) -> bool {
        matches!(
            self,
            Self::ReAsapReverse | Self::ReCostReverse | Self::ReMomentumReverse
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Momentum {
    PctUp { value: ParamOr<Percent> },
    PctDown { value: ParamOr<Percent> },
    PointsUp { value: ParamOr<i64> },
    PointsDown { value: ParamOr<i64> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LegSettings {
    pub square_off: SquareOff,
    pub trail_to_breakeven: Option<TrailToBreakeven>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SquareOff {
    Partial,
    Complete,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Slippage {
    pub pct_of_premium: Option<ParamOr<Percent>>,
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/document.rs"]
mod tests;
