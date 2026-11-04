use super::decimal::{PPB_OF_ONE, PPB_PER_PERCENT, RATIO_PLACES, time_text};
use schemars::{JsonSchema, Schema, SchemaGenerator, json_schema};
use serde::{Serialize, Serializer};
use std::borrow::Cow;
use std::collections::BTreeMap;
use time::Time;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Percent(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Ratio(pub i64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Span(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Clock(pub Time);

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamOr<T> {
    Literal(T),
    Param(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParamValue {
    Number(String),
    Text(String),
}

pub type ParamValues = BTreeMap<String, ParamValue>;

impl Percent {
    pub fn text(self) -> String {
        let sign = if self.0 < 0 { "-" } else { "" };
        let magnitude = self.0.unsigned_abs();
        let (whole, fraction) = (
            magnitude / PPB_PER_PERCENT as u64,
            magnitude % PPB_PER_PERCENT as u64,
        );
        if fraction == 0 {
            return format!("{sign}{whole}");
        }
        let digits = format!("{fraction:07}");
        format!("{sign}{whole}.{}", digits.trim_end_matches('0'))
    }
}

impl Ratio {
    pub fn text(self) -> String {
        let sign = if self.0 < 0 { "-" } else { "" };
        let magnitude = self.0.unsigned_abs();
        let (whole, fraction) = (magnitude / PPB_OF_ONE as u64, magnitude % PPB_OF_ONE as u64);
        if fraction == 0 {
            return format!("{sign}{whole}");
        }
        let digits = format!("{fraction:0RATIO_PLACES$}");
        format!("{sign}{whole}.{}", digits.trim_end_matches('0'))
    }

    pub fn value(self) -> f64 {
        self.0 as f64 / PPB_OF_ONE as f64
    }
}

impl Serialize for Ratio {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let number: serde_json::Number = self.text().parse().map_err(serde::ser::Error::custom)?;
        number.serialize(to)
    }
}

impl JsonSchema for Ratio {
    fn schema_name() -> Cow<'static, str> {
        "Ratio".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "number",
            "minimum": 0,
            "description": "a plain number (0.25), at most 9 decimal places"
        })
    }
}

impl Serialize for Percent {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let number: serde_json::Number = self.text().parse().map_err(serde::ser::Error::custom)?;
        number.serialize(to)
    }
}

impl JsonSchema for Percent {
    fn schema_name() -> Cow<'static, str> {
        "Percent".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "number",
            "description": "a number of percent (25 is 25%), at most 7 decimal places"
        })
    }
}

impl Span {
    pub fn text(self) -> String {
        match self.0 {
            seconds if seconds % 3_600 == 0 => format!("{}h", seconds / 3_600),
            seconds if seconds % 60 == 0 => format!("{}m", seconds / 60),
            seconds => format!("{seconds}s"),
        }
    }
}

impl Serialize for Span {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&self.text())
    }
}

impl JsonSchema for Span {
    fn schema_name() -> Cow<'static, str> {
        "Span".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "pattern": "^[0-9]+[smh]$",
            "description": "a duration: 90s, 5m, 2h"
        })
    }
}

impl Serialize for Clock {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.serialize_str(&time_text(self.0))
    }
}

impl JsonSchema for Clock {
    fn schema_name() -> Cow<'static, str> {
        "Clock".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": "string",
            "pattern": "^[0-2][0-9]:[0-5][0-9]:[0-5][0-9]$",
            "description": "a time of day, HH:MM:SS, IST"
        })
    }
}

impl<T: Serialize> Serialize for ParamOr<T> {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Literal(value) => value.serialize(to),
            Self::Param(name) => BTreeMap::from([("param", name)]).serialize(to),
        }
    }
}

impl<T: JsonSchema> JsonSchema for ParamOr<T> {
    fn schema_name() -> Cow<'static, str> {
        format!("ParamOr{}", T::schema_name()).into()
    }

    fn json_schema(generator: &mut SchemaGenerator) -> Schema {
        let literal = generator.subschema_for::<T>();
        json_schema!({
            "anyOf": [
                literal,
                {
                    "type": "object",
                    "properties": { "param": { "type": "string" } },
                    "required": ["param"],
                    "additionalProperties": false
                }
            ]
        })
    }
}

impl Serialize for ParamValue {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            Self::Number(text) => {
                let number: serde_json::Number = text.parse().map_err(serde::ser::Error::custom)?;
                number.serialize(to)
            }
            Self::Text(text) => to.serialize_str(text),
        }
    }
}

impl JsonSchema for ParamValue {
    fn schema_name() -> Cow<'static, str> {
        "ParamValue".into()
    }

    fn json_schema(_: &mut SchemaGenerator) -> Schema {
        json_schema!({
            "type": ["number", "string"],
            "description": "a number, a percentage, a time or a duration, read exactly from its text"
        })
    }
}

impl<T: Copy> ParamOr<T> {
    pub fn resolve(&self, values: &ParamValues, read: fn(&ParamValue) -> Option<T>) -> Option<T> {
        match self {
            Self::Literal(value) => Some(*value),
            Self::Param(name) => values.get(name).and_then(read),
        }
    }

    pub fn literal(&self) -> Option<T> {
        match self {
            Self::Literal(value) => Some(*value),
            Self::Param(_) => None,
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/spec/values.rs"]
mod tests;
