use crate::results::json::{parse_json, write_json};
use crate::whatif::errors::Dialled;
use crate::whatif::form::{Dial, Form, Group, Key, Shape};
use crate::whatif::growth::Growth;
use crate::whatif::inputs::Inputs;
use crate::whatif::lock::sha256_hex;
use crate::whatif::make::YearRule;
use crate::whatif::rules::Alone;
use serde::{Deserialize, Serialize};
use std::path::Path;
use time::Date;

pub const FIRST_VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyDial {
    pub key: Key,
    pub time: f64,
    pub time_range: Option<[f64; 2]>,
    pub drift: f64,
    pub drift_range: Option<[f64; 2]>,
    pub drift_inside: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bend: Option<Growth>,
    pub dial: Dial,
    pub ranges: Vec<[f64; 2]>,
    pub days: usize,
    pub from: Group,
    pub inside: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct YearDials {
    pub year: i32,
    pub dials: Vec<KeyDial>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChosenRule {
    pub version: u32,
    pub made_on: String,
    pub form: Form,
    pub commit: String,
    pub code_version: String,
    pub marks_sha256: String,
    pub marks_passed: bool,
    pub inputs: Inputs,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bends_sha256: Option<String>,
    pub years: Vec<YearDials>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Sealed {
    checksum: String,
    rule: ChosenRule,
}

#[derive(Debug, thiserror::Error)]
pub enum RuleError {
    #[error("no rule can be read from it: {0}")]
    Unreadable(String),
    #[error("its checksum does not fit what it holds")]
    Checksum,
    #[error("it is version {0} of a rule, and this code reads version 1")]
    Version(u32),
    #[error("the rule could not be written: {0}")]
    Write(String),
}

impl ChosenRule {
    pub fn dials_of(form: Form, rules: &[YearRule]) -> Vec<YearDials> {
        let of_year = |rule: &YearRule| YearDials {
            year: rule.year,
            dials: Key::all()
                .filter_map(|key| {
                    let made = rule.at(form, key)?;
                    let alone = made.time.alone();
                    Some(KeyDial {
                        key,
                        time: alone.time,
                        time_range: made.time.time_range,
                        drift: alone.drift,
                        drift_range: made.time.drift_range,
                        drift_inside: made.time.drift_inside,
                        bend: alone.bend,
                        dial: made.dial,
                        ranges: made.ranges.clone(),
                        days: made.days,
                        from: made.from,
                        inside: made.all_inside(),
                    })
                })
                .collect(),
        };
        let held = rules.iter().filter(|rule| !rule.is_empty());
        held.map(of_year).collect()
    }

    pub fn for_day(&self, date: Date) -> Option<InYear<'_>> {
        self.for_year(date.year())
    }

    pub fn for_year(&self, year: i32) -> Option<InYear<'_>> {
        let held = self.years.iter().find(|held| held.year == year)?;
        Some(InYear {
            shape: self.form.shape,
            dials: &held.dials,
        })
    }

    pub fn growth(&self, year: i32, days_left: usize) -> Option<Growth> {
        let held = self.years.iter().find(|held| held.year == year)?;
        let near = held.dials.iter();
        let near = near.filter(|held| held.from.days_left() == Some(days_left));
        let mut bends = near.map(|held| held.bend);
        let first = bends.next()??;
        bends.all(|bend| bend == Some(first)).then_some(first)
    }

    fn checksum(&self) -> String {
        sha256_hex(&serde_json::to_vec(self).unwrap_or_default())
    }

    pub fn write(&self, path: &Path) -> Result<(), RuleError> {
        let sealed = Sealed {
            checksum: self.checksum(),
            rule: self.clone(),
        };
        write_json(path, &sealed).map_err(|error| RuleError::Write(error.to_string()))
    }

    pub fn read(path: &Path) -> Result<Self, RuleError> {
        Self::parse(&std::fs::read(path).map_err(|error| RuleError::Unreadable(error.to_string()))?)
    }

    pub fn parse(bytes: &[u8]) -> Result<Self, RuleError> {
        let sealed: Sealed =
            parse_json(bytes).map_err(|error| RuleError::Unreadable(error.to_string()))?;
        if sealed.rule.checksum() != sealed.checksum {
            return Err(RuleError::Checksum);
        }
        if sealed.rule.version != FIRST_VERSION {
            return Err(RuleError::Version(sealed.rule.version));
        }
        Ok(sealed.rule)
    }
}

#[derive(Debug, Clone, Copy)]
pub struct InYear<'a> {
    shape: Shape,
    dials: &'a [KeyDial],
}

impl InYear<'_> {
    pub(super) fn held(&self, key: Key) -> Option<&KeyDial> {
        self.dials.iter().find(|held| held.key == key)
    }
}

impl Dialled for InYear<'_> {
    fn shape(&self) -> Shape {
        self.shape
    }

    fn alone(&self, key: Key) -> Option<Alone> {
        let held = self.held(key)?;
        Some(Alone {
            time: held.time,
            drift: held.drift,
            bend: held.bend,
        })
    }

    fn dial(&self, key: Key) -> Option<Dial> {
        Some(self.held(key)?.dial)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/whatif/rule.rs"]
pub(crate) mod tests;
