use crate::splits::StockSplit;
use crate::stand_ins::{BareLots, StandIns};
use serde::Serialize;
use std::collections::BTreeMap;
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Catalogue {
    pub as_of_ts: u64,
    pub range: Option<RangeAsked>,
    pub include_untrusted_days: bool,
    pub underlyings: Vec<UnderlyingEntry>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RangeAsked {
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct UnderlyingEntry {
    pub name: String,
    pub kind: &'static str,
    pub exchange: Option<&'static str>,
    pub derivatives_segment: Option<&'static str>,
    pub instruments: Vec<InstrumentEntry>,
    pub untrusted_days: Vec<String>,
    pub unscanned_days: Vec<String>,
    pub backtestable: bool,
    pub reasons: Vec<Reason>,
    pub sources: Vec<&'static str>,
    pub minute_instruments: Vec<&'static str>,
    #[serde(skip)]
    pub option_expiries: Vec<Date>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub splits: Vec<StockSplit>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct InstrumentEntry {
    pub instrument: &'static str,
    pub source: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub canonical: Option<bool>,
    pub first_date: Option<String>,
    pub last_date: Option<String>,
    pub days: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trusted_days: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backtestable: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reasons: Option<Vec<Reason>>,
    #[serde(skip_serializing_if = "StandIns::is_empty")]
    pub stand_ins: StandIns,
    #[serde(skip)]
    pub bare_lots: Option<BareLots>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reason {
    pub code: &'static str,
    pub instrument: Option<&'static str>,
    pub message: String,
    #[serde(flatten)]
    pub fields: BTreeMap<&'static str, String>,
}

impl Reason {
    pub fn new(code: &'static str, instrument: Option<&'static str>, message: String) -> Self {
        Self {
            code,
            instrument,
            message,
            fields: BTreeMap::new(),
        }
    }

    pub fn with(mut self, name: &'static str, value: impl ToString) -> Self {
        self.fields.insert(name, value.to_string());
        self
    }
}
