use super::values::{Clock, ParamOr, ParamValue, Percent};
use crate::results::settings::{DayOfWeek, VixFilter, optional_dates};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Serialize, Serializer};
use std::borrow::Cow;
use std::collections::BTreeMap;
use time::Date;

pub const SCHEMA_VERSION: u32 = 1;
pub const MAX_LEGS: usize = 10;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(transform = super::schema::document_unbuilt)]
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
    pub parameters: BTreeMap<String, Parameter>,
    pub timing: Timing,
    pub filters: Filters,
    pub legs: Vec<Leg>,
    pub leg_settings: LegSettings,
    pub overall_risk: Option<OverallRisk>,
    pub entry: Entry,
    pub slippage: Slippage,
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum EntryTime {
    At(ParamOr<Clock>),
    Between([ParamOr<Clock>; 2]),
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(transform = super::schema::filters_unbuilt)]
pub struct Filters {
    pub dte: Option<Vec<i16>>,
    pub weekdays: Option<Vec<DayOfWeek>>,
    pub vix: Option<VixFilter>,
    #[serde(serialize_with = "optional_dates::serialize")]
    #[schemars(with = "Option<Vec<String>>")]
    pub excluded_dates: Option<Vec<Date>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(transform = super::schema::leg_unbuilt)]
pub struct Leg {
    pub id: String,
    pub instrument: Instrument,
    pub action: Action,
    pub lots: ParamOr<u32>,
    pub strike: Option<StrikeRule>,
    pub risk: LegRisk,
    pub reentry: Option<Reentry>,
    pub momentum: Option<Momentum>,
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum StrikeRule {
    StrikeType { selection: Selection },
    ExactStrike { strike_paise: ParamOr<i64> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Selection {
    Atm,
    Itm(u8),
    Otm(u8),
}

pub const MAX_STRIKES_AWAY: u8 = 20;

impl Selection {
    pub fn text(self) -> String {
        match self {
            Self::Atm => "ATM".to_string(),
            Self::Itm(steps) => format!("ITM{steps}"),
            Self::Otm(steps) => format!("OTM{steps}"),
        }
    }

    pub fn from_text(text: &str) -> Option<Self> {
        if text == "ATM" {
            return Some(Self::Atm);
        }
        let (make, steps): (fn(u8) -> Self, &str) = match text.split_at_checked(3)? {
            ("ITM", steps) => (Self::Itm, steps),
            ("OTM", steps) => (Self::Otm, steps),
            _ => return None,
        };
        let canonical = steps.bytes().all(|byte| byte.is_ascii_digit()) && !steps.starts_with('0');
        let steps: u8 = steps.parse().ok().filter(|_| canonical)?;
        (1..=MAX_STRIKES_AWAY).contains(&steps).then(|| make(steps))
    }

    pub fn all() -> Vec<String> {
        let away =
            |make: fn(u8) -> Self| (1..=MAX_STRIKES_AWAY).map(move |steps| make(steps).text());
        std::iter::once("ATM".to_string())
            .chain(away(Self::Itm))
            .chain(away(Self::Otm))
            .collect()
    }
}

impl Serialize for Selection {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&self.text())
    }
}

impl JsonSchema for Selection {
    fn schema_name() -> Cow<'static, str> {
        "Selection".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({ "type": "string", "enum": Self::all() })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(transform = super::schema::leg_risk_unbuilt)]
pub struct LegRisk {
    pub stop_loss: Option<LegLevel>,
    pub target: Option<LegLevel>,
    pub check_on: CheckOn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum LegLevel {
    Pct { value: ParamOr<Percent> },
    Points { value_paise: ParamOr<i64> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum CheckOn {
    Ltp,
    Touch,
    CandleClose {
        timeframe: super::series::BarTimeframe,
    },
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
    ReCost,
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
#[schemars(transform = super::schema::leg_settings_unbuilt)]
pub struct LegSettings {
    pub square_off: SquareOff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum SquareOff {
    Partial,
    Complete,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(transform = super::schema::overall_risk_unbuilt)]
pub struct OverallRisk {
    pub stop_loss: Option<OverallLevel>,
    pub check_on: CheckOn,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum OverallLevel {
    Mtm { value_paise: ParamOr<i64> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Entry {
    AtTime,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Slippage {
    pub pct_of_premium: Option<ParamOr<Percent>>,
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/document.rs"]
mod tests;
