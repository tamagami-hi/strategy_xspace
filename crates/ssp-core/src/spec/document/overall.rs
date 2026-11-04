use super::risk::{CheckOn, LockAndTrail};
use crate::spec::values::{ParamOr, Percent};
use schemars::JsonSchema;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OverallRisk {
    pub stop_loss: Option<OverallLevel>,
    pub target: Option<OverallLevel>,
    pub trailing: Option<OverallTrailing>,
    pub lock_and_trail: Option<LockAndTrail>,
    pub daily_limits: Option<DailyLimits>,
    pub hybrid_stop_loss: Option<HybridStopLoss>,
    pub check_on: CheckOn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum OverallLevel {
    Mtm { value_paise: ParamOr<i64> },
    PremiumPct { value: ParamOr<Percent> },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct OverallTrailing {
    pub x_paise: ParamOr<i64>,
    pub y_paise: ParamOr<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DailyLimits {
    pub max_loss_paise: Option<ParamOr<i64>>,
    pub max_profit_paise: Option<ParamOr<i64>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HybridStopLoss {
    pub mode: HybridMode,
    pub activation_decay_percent: ParamOr<Percent>,
    pub base_sl: ParamOr<i64>,
    pub hard_sl: ParamOr<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub scaling_factor: Option<ParamOr<i64>>,
    pub trail_down_with_profit: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trail_distance_paise: Option<ParamOr<i64>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum HybridMode {
    ProtectProfit,
    CutLoss,
}
