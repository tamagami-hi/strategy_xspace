use crate::spec::values::{ParamOr, Ratio};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Serialize, Serializer};
use serde_json::Value;
use std::borrow::Cow;

pub const MIN_PREMIUM: &str = "min_premium_paise";

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum StrikeRule {
    StrikeType {
        selection: Selection,
    },
    PremiumRange {
        lower_paise: ParamOr<i64>,
        upper_paise: ParamOr<i64>,
    },
    ClosestPremium {
        target_paise: ParamOr<i64>,
        #[serde(skip_serializing_if = "Option::is_none")]
        max_deviation_paise: Option<ParamOr<i64>>,
    },
    PremiumGte {
        threshold_paise: ParamOr<i64>,
    },
    PremiumLte {
        threshold_paise: ParamOr<i64>,
    },
    StraddleWidth {
        multiplier: ParamOr<Ratio>,
        direction: Direction,
    },
    ClosestDelta {
        target: ParamOr<Ratio>,
    },
    DeltaRange {
        lower: ParamOr<Ratio>,
        upper: ParamOr<Ratio>,
    },
    ExactStrike {
        strike_paise: ParamOr<i64>,
    },
    ChainPick {
        #[serde(flatten)]
        pick: ChainPick,
        picked_on: String,
    },
}

impl StrikeRule {
    pub fn reads_delta(&self) -> bool {
        matches!(self, Self::ClosestDelta { .. } | Self::DeltaRange { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LegStrike {
    #[serde(flatten)]
    pub rule: StrikeRule,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min_premium_paise: Option<ParamOr<i64>>,
}

impl LegStrike {
    pub fn reads_delta(&self) -> bool {
        self.rule.reads_delta()
    }

    pub fn unfloored(&self) -> Self {
        Self {
            rule: self.rule.clone(),
            min_premium_paise: None,
        }
    }
}

impl JsonSchema for LegStrike {
    fn schema_name() -> Cow<'static, str> {
        "StrikeRule".into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let floor = generator.subschema_for::<Option<ParamOr<i64>>>().to_value();
        let mut schema = StrikeRule::json_schema(generator);
        let variants = schema.get_mut("oneOf").and_then(Value::as_array_mut);
        for variant in variants.into_iter().flatten() {
            let properties = variant.get_mut("properties").and_then(Value::as_object_mut);
            if let Some(properties) = properties {
                properties.insert(MIN_PREMIUM.to_string(), floor.clone());
            }
        }
        schema
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    Up,
    Down,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, JsonSchema)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum ChainPick {
    Offset { steps: ParamOr<i64> },
    Exact { strike_paise: ParamOr<i64> },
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
