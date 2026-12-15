use crate::results::ResultsError;
use crate::results::table::{
    Columns, Table, at, dates, days_date, field, optional, optional_strings, strings, text_at,
    values,
};
use arrow::array::ArrayRef;
use arrow::datatypes::{DataType, Field, Int64Type, UInt32Type};
use time::Date;

pub const HELD_ON_FILE: &str = "held_on.parquet";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HeldOnRow {
    pub date: Date,
    pub stop_ts: i64,
    pub by: String,
    pub on: String,
    pub trade_id: Option<u32>,
    pub held_to_ts: Option<i64>,
    pub held_to_price: Option<i64>,
    pub price_basis: Option<String>,
    pub unknown: Option<String>,
}

impl Table for HeldOnRow {
    fn fields() -> Vec<Field> {
        vec![
            field("date", DataType::Date32, false),
            field("stop_ts", DataType::Int64, false),
            field("by", DataType::Utf8, false),
            field("on", DataType::Utf8, false),
            field("trade_id", DataType::UInt32, true),
            field("held_to_ts", DataType::Int64, true),
            field("held_to_price", DataType::Int64, true),
            field("price_basis", DataType::Utf8, true),
            field("unknown", DataType::Utf8, true),
        ]
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        Ok(vec![
            dates(rows.iter().map(|row| row.date)),
            values::<Int64Type, _>(rows.iter().map(|row| row.stop_ts)),
            strings(rows.iter().map(|row| row.by.as_str())),
            strings(rows.iter().map(|row| row.on.as_str())),
            optional::<UInt32Type, _>(rows.iter().map(|row| row.trade_id)),
            optional::<Int64Type, _>(rows.iter().map(|row| row.held_to_ts)),
            optional::<Int64Type, _>(rows.iter().map(|row| row.held_to_price)),
            optional_strings(rows.iter().map(|row| row.price_basis.as_deref())),
            optional_strings(rows.iter().map(|row| row.unknown.as_deref())),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (date, stop_ts, by, on) = (
            columns.dates(),
            columns.i64(),
            columns.strings(),
            columns.strings(),
        );
        let (trade, held_to_ts, held_to_price) = (columns.u32(), columns.i64(), columns.i64());
        let (basis, unknown) = (columns.strings(), columns.strings());
        (0..date.len())
            .map(|row| {
                Ok(Self {
                    date: days_date("date", date.value(row))?,
                    stop_ts: stop_ts.value(row),
                    by: by.value(row).to_string(),
                    on: on.value(row).to_string(),
                    trade_id: at(trade, row),
                    held_to_ts: at(held_to_ts, row),
                    held_to_price: at(held_to_price, row),
                    price_basis: text_at(basis, row).map(str::to_string),
                    unknown: text_at(unknown, row).map(str::to_string),
                })
            })
            .collect()
    }
}
