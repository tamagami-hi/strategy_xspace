use schemars::JsonSchema;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::BTreeMap;
use time::macros::format_description;
use time::{Date, Weekday};

time::serde::format_description!(pub iso_date, Date, "[year]-[month]-[day]");

#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "lowercase")]
pub enum DayOfWeek {
    Mon,
    Tue,
    Wed,
    Thu,
    Fri,
    Sat,
    Sun,
}

impl DayOfWeek {
    pub const ALL: [Self; 7] = [
        Self::Mon,
        Self::Tue,
        Self::Wed,
        Self::Thu,
        Self::Fri,
        Self::Sat,
        Self::Sun,
    ];

    pub fn of(date: Date) -> Self {
        match date.weekday() {
            Weekday::Monday => Self::Mon,
            Weekday::Tuesday => Self::Tue,
            Weekday::Wednesday => Self::Wed,
            Weekday::Thursday => Self::Thu,
            Weekday::Friday => Self::Fri,
            Weekday::Saturday => Self::Sat,
            Weekday::Sunday => Self::Sun,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Mon => "mon",
            Self::Tue => "tue",
            Self::Wed => "wed",
            Self::Thu => "thu",
            Self::Fri => "fri",
            Self::Sat => "sat",
            Self::Sun => "sun",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|day| day.name() == name)
    }

    pub fn number(self) -> i8 {
        match self {
            Self::Mon => 1,
            Self::Tue => 2,
            Self::Wed => 3,
            Self::Thu => 4,
            Self::Fri => 5,
            Self::Sat => 6,
            Self::Sun => 7,
        }
    }

    pub fn from_number(number: i8) -> Option<Self> {
        let index = usize::try_from(number).ok()?.checked_sub(1)?;
        Self::ALL.get(index).copied()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SlippageScope {
    #[default]
    EveryFill,
    EntryOnly,
    ExitOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SpecialSessions {
    #[default]
    Include,
    LeaveOut,
}

impl SpecialSessions {
    pub fn is_include(&self) -> bool {
        *self == Self::Include
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Include => "include",
            Self::LeaveOut => "leave_out",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Include, Self::LeaveOut]
            .into_iter()
            .find(|choice| choice.name() == name)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum VixOp {
    Above,
    Below,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum VixAt {
    Entry,
    DayOpen,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VixFilter {
    pub op: VixOp,
    pub value_x100: i64,
    pub at: VixAt,
    #[serde(default)]
    pub origin: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Settings {
    pub slippage_pct_ppb: Option<i64>,
    pub slippage_scope: SlippageScope,
    pub vix: Option<VixFilter>,
    pub dte: Option<Vec<i16>>,
    pub weekdays: Option<Vec<DayOfWeek>>,
    #[serde(with = "optional_dates")]
    pub excluded_dates: Option<Vec<Date>>,
    pub regimes: Option<BTreeMap<String, Vec<String>>>,
    #[serde(skip)]
    pub special_sessions: SpecialSessions,
}

pub mod optional_dates {
    use super::*;

    pub fn serialize<S: Serializer>(dates: &Option<Vec<Date>>, to: S) -> Result<S::Ok, S::Error> {
        let format = format_description!("[year]-[month]-[day]");
        let texts: Option<Vec<String>> = dates
            .as_ref()
            .map(|dates| {
                dates
                    .iter()
                    .map(|date| date.format(&format))
                    .collect::<Result<_, _>>()
            })
            .transpose()
            .map_err(serde::ser::Error::custom)?;
        texts.serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Option<Vec<Date>>, D::Error> {
        let format = format_description!("[year]-[month]-[day]");
        let texts: Option<Vec<String>> = Option::deserialize(from)?;
        texts
            .map(|texts| {
                texts
                    .iter()
                    .map(|text| Date::parse(text, &format))
                    .collect::<Result<_, _>>()
            })
            .transpose()
            .map_err(serde::de::Error::custom)
    }
}

pub mod optional_date_map {
    use super::*;

    type Days = Option<BTreeMap<Date, Option<i16>>>;

    pub fn serialize<S: Serializer>(days: &Days, to: S) -> Result<S::Ok, S::Error> {
        let format = format_description!("[year]-[month]-[day]");
        let texts: Option<BTreeMap<String, Option<i16>>> = days
            .as_ref()
            .map(|days| {
                days.iter()
                    .map(|(date, value)| Ok((date.format(&format)?, *value)))
                    .collect::<Result<_, time::error::Format>>()
            })
            .transpose()
            .map_err(serde::ser::Error::custom)?;
        texts.serialize(to)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(from: D) -> Result<Days, D::Error> {
        let format = format_description!("[year]-[month]-[day]");
        let texts: Option<BTreeMap<String, Option<i16>>> = Option::deserialize(from)?;
        texts
            .map(|texts| {
                texts
                    .iter()
                    .map(|(text, value)| Ok((Date::parse(text, &format)?, *value)))
                    .collect::<Result<_, time::error::Parse>>()
            })
            .transpose()
            .map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/settings.rs"]
mod tests;
