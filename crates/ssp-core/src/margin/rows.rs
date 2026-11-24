use super::day::{FileRead, MarginDay};
use super::unknown::Unknown;
use super::walk::Walked;
use crate::results::ResultsError;
use crate::results::table::{
    Columns, Table, at, bools, dates, days_date, field, optional, optional_strings, strings,
    text_at,
};
use arrow::array::ArrayRef;
use arrow::datatypes::{DataType, Field, Int64Type};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use time::Date;

pub const MARGIN_FILE: &str = "margin.parquet";
pub const RECORD_FILE: &str = "margin.json";
pub const DELIVERY_MARGIN: &str = "delivery_margin";
const MS_PER_SECOND: i64 = 1000;
const JOIN: &str = ", ";
const DETAIL_JOIN: &str = "; ";
const DECISIONS: [&str; 9] = [
    "ANA-14", "ANA-15", "ANA-16", "ANA-17", "ANA-18", "ANA-22", "ANA-23", "ANA-24", "ANA-26",
];
const OPEN: [&str; 3] = ["Q-69", "Q-70", "Q-71"];
const NOT_MODELLED: [&str; 6] = [
    "delivery margin",
    "consolidated obligations",
    "ad hoc margin",
    "a broker's add-ons",
    "cross-margin between indices",
    "the lower exposure margin of a futures calendar spread",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarginRow {
    pub date: Date,
    pub span: Option<i64>,
    pub elm: Option<i64>,
    pub premium: Option<i64>,
    pub m_t: Option<i64>,
    pub peak_ts: Option<i64>,
    pub files: String,
    pub prior_eod: bool,
    pub partial: bool,
    pub carries_long_option: bool,
    pub excludes: Option<String>,
    pub unknown_reason: Option<String>,
    pub unknown_detail: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileUsed {
    pub file: String,
    pub sha256: Option<String>,
    pub days: u32,
    pub partial: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MarginRecord {
    pub view: String,
    pub underlying: String,
    pub exchange: String,
    pub days_held: u32,
    pub days_unknown: u32,
    pub days_lost: u32,
    pub files: Vec<FileUsed>,
    pub decisions: Vec<String>,
    pub open_questions: Vec<String>,
    pub not_modelled: Vec<String>,
    pub ssp_core_version: String,
}

fn said(parts: Vec<String>, join: &str) -> Option<String> {
    (!parts.is_empty()).then(|| parts.join(join))
}

fn distinct(mut parts: Vec<String>) -> Vec<String> {
    parts.dedup();
    parts
}

impl From<&MarginDay> for MarginRow {
    fn from(day: &MarginDay) -> Self {
        let names: Vec<&str> = day.files.iter().map(|read| read.file.as_str()).collect();
        let codes = day.unknown.iter().map(|unknown| unknown.code().to_string());
        let details = day.unknown.iter().map(Unknown::words);
        Self {
            date: day.date,
            span: day.span,
            elm: day.elm,
            premium: day.premium,
            m_t: day.m_t,
            peak_ts: day.peak_second.map(|second| second as i64 * MS_PER_SECOND),
            files: names.join(JOIN),
            prior_eod: day.prior_eod,
            partial: day.partial,
            carries_long_option: day.carries_long_option,
            excludes: day
                .excludes_delivery_margin
                .then(|| DELIVERY_MARGIN.to_string()),
            unknown_reason: said(distinct(codes.collect()), JOIN),
            unknown_detail: said(details.collect(), DETAIL_JOIN),
        }
    }
}

fn files_used(days: &[MarginDay]) -> Vec<FileUsed> {
    let mut used: BTreeMap<&FileRead, u32> = BTreeMap::new();
    for read in days.iter().flat_map(|day| &day.files) {
        *used.entry(read).or_default() += 1;
    }
    used.into_iter()
        .map(|(read, days)| FileUsed {
            file: read.file.clone(),
            sha256: read.sha256.clone(),
            days,
            partial: read.partial,
        })
        .collect()
}

fn named(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}

impl MarginRecord {
    pub fn of(view: &str, underlying: &str, exchange: &str, walked: &Walked) -> Self {
        let days = &walked.days;
        let unknown = days.iter().filter(|day| day.m_t.is_none()).count();
        Self {
            view: view.to_string(),
            underlying: underlying.to_string(),
            exchange: exchange.to_string(),
            days_held: days.len() as u32,
            days_unknown: unknown as u32,
            days_lost: walked.lost as u32,
            files: files_used(days),
            decisions: named(&DECISIONS),
            open_questions: named(&OPEN),
            not_modelled: named(&NOT_MODELLED),
            ssp_core_version: env!("CARGO_PKG_VERSION").to_string(),
        }
    }
}

impl Table for MarginRow {
    fn fields() -> Vec<Field> {
        vec![
            field("date", DataType::Date32, false),
            field("span", DataType::Int64, true),
            field("elm", DataType::Int64, true),
            field("premium", DataType::Int64, true),
            field("m_t", DataType::Int64, true),
            field("peak_ts", DataType::Int64, true),
            field("files", DataType::Utf8, false),
            field("prior_eod", DataType::Boolean, false),
            field("partial", DataType::Boolean, false),
            field("carries_long_option", DataType::Boolean, false),
            field("excludes", DataType::Utf8, true),
            field("unknown_reason", DataType::Utf8, true),
            field("unknown_detail", DataType::Utf8, true),
        ]
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        let of = |pick: fn(&Self) -> Option<i64>| optional::<Int64Type, _>(rows.iter().map(pick));
        Ok(vec![
            dates(rows.iter().map(|row| row.date)),
            of(|row| row.span),
            of(|row| row.elm),
            of(|row| row.premium),
            of(|row| row.m_t),
            of(|row| row.peak_ts),
            strings(rows.iter().map(|row| row.files.as_str())),
            bools(rows.iter().map(|row| row.prior_eod)),
            bools(rows.iter().map(|row| row.partial)),
            bools(rows.iter().map(|row| row.carries_long_option)),
            optional_strings(rows.iter().map(|row| row.excludes.as_deref())),
            optional_strings(rows.iter().map(|row| row.unknown_reason.as_deref())),
            optional_strings(rows.iter().map(|row| row.unknown_detail.as_deref())),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (date, span, elm, premium) =
            (columns.dates(), columns.i64(), columns.i64(), columns.i64());
        let (m_t, peak_ts, files) = (columns.i64(), columns.i64(), columns.strings());
        let (prior_eod, partial, carries) = (columns.bools(), columns.bools(), columns.bools());
        let (excludes, reason, detail) = (columns.strings(), columns.strings(), columns.strings());
        let text = |column, row| text_at(column, row).map(str::to_string);
        (0..columns.rows())
            .map(|row| {
                Ok(Self {
                    date: days_date("date", date.value(row))?,
                    span: at(span, row),
                    elm: at(elm, row),
                    premium: at(premium, row),
                    m_t: at(m_t, row),
                    peak_ts: at(peak_ts, row),
                    files: files.value(row).to_string(),
                    prior_eod: prior_eod.value(row),
                    partial: partial.value(row),
                    carries_long_option: carries.value(row),
                    excludes: text(excludes, row),
                    unknown_reason: text(reason, row),
                    unknown_detail: text(detail, row),
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/margin/rows.rs"]
mod tests;
