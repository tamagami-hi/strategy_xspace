use super::ResultsError;
use super::table::{
    Columns, Table, at, dates, days_date, field, optional, optional_key_at, optional_keys, strings,
    values,
};
use crate::instrument::InstrumentKey;
use arrow::array::ArrayRef;
use arrow::datatypes::{DataType, Field, Int64Type, UInt16Type};
use time::Date;

pub const EVENTS_FILE: &str = "events.parquet";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    pub ts: i64,
    pub date: Date,
    pub kind: String,
    pub leg: Option<u16>,
    pub key: Option<InstrumentKey>,
    pub detail: String,
}

impl Table for Event {
    fn fields() -> Vec<Field> {
        vec![
            field("ts", DataType::Int64, false),
            field("date", DataType::Date32, false),
            field("kind", DataType::Utf8, false),
            field("leg", DataType::UInt16, true),
            field("key", DataType::Utf8, true),
            field("detail", DataType::Utf8, false),
        ]
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        Ok(vec![
            values::<Int64Type, _>(rows.iter().map(|r| r.ts)),
            dates(rows.iter().map(|r| r.date)),
            strings(rows.iter().map(|r| r.kind.as_str())),
            optional::<UInt16Type, _>(rows.iter().map(|r| r.leg)),
            optional_keys(rows.iter().map(|r| r.key.as_ref())),
            strings(rows.iter().map(|r| r.detail.as_str())),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (ts, date, kind, leg, key, detail) = (
            columns.i64(),
            columns.dates(),
            columns.strings(),
            columns.u16(),
            columns.strings(),
            columns.strings(),
        );
        (0..columns.rows())
            .map(|row| {
                Ok(Event {
                    ts: ts.value(row),
                    date: days_date("date", date.value(row))?,
                    kind: kind.value(row).to_string(),
                    leg: at(leg, row),
                    key: optional_key_at(key, row)?,
                    detail: detail.value(row).to_string(),
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/events.rs"]
mod tests;
