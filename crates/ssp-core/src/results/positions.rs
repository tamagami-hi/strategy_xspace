use super::ResultsError;
use super::table::{
    Columns, Table, at, dates, days_date, field, nano_type, nanos, optional, values,
};
use arrow::array::ArrayRef;
use arrow::datatypes::{DataType, Field, Int16Type, Int32Type, Int64Type, UInt16Type, UInt32Type};
use time::Date;

pub const POSITIONS_FILE: &str = "positions.parquet";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Position {
    pub position: u32,
    pub book: u16,
    pub legs: u16,
    pub entry_ts: i64,
    pub exit_ts: Option<i64>,
    pub entry_date: Date,
    pub dte: Option<i16>,
    pub gross_pnl: Option<i64>,
    pub spread_slippage: Option<i64>,
    pub charges: Option<i128>,
    pub pct_slippage: Option<i128>,
    pub net_pnl: Option<i128>,
    pub mae: Option<i64>,
    pub mfe: Option<i64>,
    pub holding_seconds: Option<i32>,
}

impl Table for Position {
    fn fields() -> Vec<Field> {
        vec![
            field("position", DataType::UInt32, false),
            field("book", DataType::UInt16, false),
            field("legs", DataType::UInt16, false),
            field("entry_ts", DataType::Int64, false),
            field("exit_ts", DataType::Int64, true),
            field("entry_date", DataType::Date32, false),
            field("dte", DataType::Int16, true),
            field("gross_pnl", DataType::Int64, true),
            field("spread_slippage", DataType::Int64, true),
            field("charges", nano_type(), true),
            field("pct_slippage", nano_type(), true),
            field("net_pnl", nano_type(), true),
            field("mae", DataType::Int64, true),
            field("mfe", DataType::Int64, true),
            field("holding_seconds", DataType::Int32, true),
        ]
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        Ok(vec![
            values::<UInt32Type, _>(rows.iter().map(|r| r.position)),
            values::<UInt16Type, _>(rows.iter().map(|r| r.book)),
            values::<UInt16Type, _>(rows.iter().map(|r| r.legs)),
            values::<Int64Type, _>(rows.iter().map(|r| r.entry_ts)),
            optional::<Int64Type, _>(rows.iter().map(|r| r.exit_ts)),
            dates(rows.iter().map(|r| r.entry_date)),
            optional::<Int16Type, _>(rows.iter().map(|r| r.dte)),
            optional::<Int64Type, _>(rows.iter().map(|r| r.gross_pnl)),
            optional::<Int64Type, _>(rows.iter().map(|r| r.spread_slippage)),
            nanos(rows.iter().map(|r| r.charges))?,
            nanos(rows.iter().map(|r| r.pct_slippage))?,
            nanos(rows.iter().map(|r| r.net_pnl))?,
            optional::<Int64Type, _>(rows.iter().map(|r| r.mae)),
            optional::<Int64Type, _>(rows.iter().map(|r| r.mfe)),
            optional::<Int32Type, _>(rows.iter().map(|r| r.holding_seconds)),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (position, book, legs) = (columns.u32(), columns.u16(), columns.u16());
        let (entry_ts, exit_ts, entry_date, dte) =
            (columns.i64(), columns.i64(), columns.dates(), columns.i16());
        let (gross, slippage, charges, pct, net) = (
            columns.i64(),
            columns.i64(),
            columns.nanos(),
            columns.nanos(),
            columns.nanos(),
        );
        let (mae, mfe, holding) = (columns.i64(), columns.i64(), columns.i32());
        (0..columns.rows())
            .map(|row| {
                Ok(Position {
                    position: position.value(row),
                    book: book.value(row),
                    legs: legs.value(row),
                    entry_ts: entry_ts.value(row),
                    exit_ts: at(exit_ts, row),
                    entry_date: days_date("entry_date", entry_date.value(row))?,
                    dte: at(dte, row),
                    gross_pnl: at(gross, row),
                    spread_slippage: at(slippage, row),
                    charges: at(charges, row),
                    pct_slippage: at(pct, row),
                    net_pnl: at(net, row),
                    mae: at(mae, row),
                    mfe: at(mfe, row),
                    holding_seconds: at(holding, row),
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/positions.rs"]
mod tests;
