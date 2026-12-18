use super::FutureSlot;
use super::overall::OverallLevel;
use super::risk::CheckOn;
use crate::spec::values::{Clock, ParamOr, Percent};
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Entry {
    AtTime,
    OverallMomentum {
        on: MomentumOn,
        #[serde(rename = "move")]
        direction: MomentumMove,
        value_paise: ParamOr<i64>,
    },
    RangeBreakout(RangeBreakout),
    Condition {
        expr: String,
        max_entries: ParamOr<u32>,
    },
    ConditionSides {
        max_entries: ParamOr<u32>,
        #[serde(skip_serializing_if = "Books::is_shared")]
        books: Books,
        sides: Vec<EntrySide>,
    },
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Books {
    #[default]
    Shared,
    PerSide,
}

impl Books {
    pub fn is_shared(&self) -> bool {
        *self == Self::Shared
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EntrySide {
    pub expr: String,
    pub open: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_entries: Option<ParamOr<u32>>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub exit_conditions: Vec<ExitCondition>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stop_loss: Option<OverallLevel>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExitCondition {
    pub expr: String,
    pub exit: ExitScope,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ExitScope {
    All,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MomentumOn {
    CombinedPremium,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum MomentumMove {
    PointsUp,
    PointsDown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
pub struct RangeBreakout {
    pub kind: BreakoutKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub range_days: Option<ParamOr<u32>>,
    pub source: BreakoutSource,
    pub range_start: ParamOr<Clock>,
    pub range_end: ParamOr<Clock>,
    pub breakout: BreakoutSide,
    pub buffer: Buffer,
    pub on_high: BreakoutOpen,
    pub on_low: BreakoutOpen,
    pub stop_loss_at_range: Option<RangeStop>,
    pub check_on: CheckOn,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BreakoutKind {
    Intraday,
    Btst,
    Positional,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BreakoutSource {
    Spot,
    Future(FutureSlot),
    Leg(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BreakoutSide {
    High,
    Low,
    Either,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Buffer {
    Points { value_paise: ParamOr<i64> },
    Pct { value: ParamOr<Percent> },
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct BreakoutOpen {
    pub open: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RangeStop {
    OppositeEnd,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OneAtATime {
    pub pick: OneAtATimePick,
    pub max_entries: ParamOr<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum OneAtATimePick {
    HighestPremium,
}
