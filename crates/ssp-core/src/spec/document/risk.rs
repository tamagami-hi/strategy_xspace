use crate::spec::series::BarTimeframe;
use crate::spec::values::{ParamOr, Percent, Span};
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LegRisk {
    pub stop_loss: Option<LegLevel>,
    pub target: Option<LegLevel>,
    pub trailing: Option<Trailing>,
    pub timed_trailing: Option<TimedTrailing>,
    pub lock_and_trail: Option<LockAndTrail>,
    pub check_on: CheckOn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum LegLevel {
    Pct {
        value: ParamOr<Percent>,
    },
    Points {
        value_paise: ParamOr<i64>,
    },
    Premium {
        level_paise: ParamOr<i64>,
    },
    ExprAtEntry {
        expr: String,
        #[serde(rename = "as")]
        unit: LevelUnit,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum LevelUnit {
    Points,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Trailing {
    pub x: TrailStep,
    pub y: TrailStep,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum TrailStep {
    Pct { value: ParamOr<Percent> },
    Points { value_paise: ParamOr<i64> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TimedTrailing {
    pub start_after: ParamOr<Span>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct LockAndTrail {
    pub lock_at_paise: ParamOr<i64>,
    pub lock_profit_paise: ParamOr<i64>,
    pub trail_every_paise: ParamOr<i64>,
    pub trail_by_paise: ParamOr<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum CheckOn {
    Ltp,
    Touch,
    CandleClose { timeframe: BarTimeframe },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TrailToBreakeven {
    pub mode: BreakevenMode,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum BreakevenMode {
    AllLegs,
    SlLegsOnly,
}
