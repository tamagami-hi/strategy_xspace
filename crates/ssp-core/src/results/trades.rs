use super::ResultsError;
use super::fills::{FillReason, Side};
use super::settings::DayOfWeek;
use super::table::{
    Columns, Table, at, dates, days_date, field, key_at, keys, nano_type, nanos, optional,
    optional_dates, optional_strings, strings, text_at, values,
};
use crate::instrument::InstrumentKey;
use arrow::array::ArrayRef;
use arrow::datatypes::{
    DataType, Field, Int8Type, Int16Type, Int32Type, Int64Type, UInt16Type, UInt32Type,
};
use time::Date;

pub const TRADES_FILE: &str = "trades.parquet";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OptionType {
    Ce,
    Pe,
}

impl OptionType {
    pub fn name(self) -> &'static str {
        match self {
            Self::Ce => "CE",
            Self::Pe => "PE",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "CE" => Some(Self::Ce),
            "PE" => Some(Self::Pe),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trade {
    pub trade_id: u32,
    pub leg: u16,
    pub key: InstrumentKey,
    pub underlying: String,
    pub option_type: Option<OptionType>,
    pub strike: Option<i64>,
    pub expiry: Option<Date>,
    pub dte: Option<i16>,
    pub entry_ts: i64,
    pub exit_ts: Option<i64>,
    pub entry_date: Date,
    pub weekday: DayOfWeek,
    pub side: Side,
    pub quantity: i64,
    pub entry_price: i64,
    pub exit_price: Option<i64>,
    pub gross_pnl: Option<i64>,
    pub spread_slippage: Option<i64>,
    pub charges: Option<i128>,
    pub net_pnl: Option<i128>,
    pub mae: i64,
    pub mfe: i64,
    pub holding_seconds: Option<i32>,
    pub exit_reason: FillReason,
    pub re_entry_count: i16,
    pub entry_fill_id: u32,
    pub exit_fill_id: Option<u32>,
    pub vix_entry: Option<i64>,
}

impl Trade {
    pub fn trade_fields() -> Vec<Field> {
        vec![
            field("trade_id", DataType::UInt32, false),
            field("leg", DataType::UInt16, false),
            field("key", DataType::Utf8, false),
            field("underlying", DataType::Utf8, false),
            field("option_type", DataType::Utf8, true),
            field("strike", DataType::Int64, true),
            field("expiry", DataType::Date32, true),
            field("dte", DataType::Int16, true),
            field("entry_ts", DataType::Int64, false),
            field("exit_ts", DataType::Int64, true),
            field("entry_date", DataType::Date32, false),
            field("weekday", DataType::Int8, false),
            field("side", DataType::Int8, false),
            field("quantity", DataType::Int64, false),
            field("entry_price", DataType::Int64, false),
            field("exit_price", DataType::Int64, true),
            field("gross_pnl", DataType::Int64, true),
            field("spread_slippage", DataType::Int64, true),
            field("charges", nano_type(), true),
            field("net_pnl", nano_type(), true),
            field("mae", DataType::Int64, false),
            field("mfe", DataType::Int64, false),
            field("holding_seconds", DataType::Int32, true),
            field("exit_reason", DataType::Utf8, false),
            field("re_entry_count", DataType::Int16, false),
            field("entry_fill_id", DataType::UInt32, false),
            field("exit_fill_id", DataType::UInt32, true),
            field("vix_entry", DataType::Int64, true),
        ]
    }

    pub fn trade_columns<'a, I>(rows: I) -> Result<Vec<ArrayRef>, ResultsError>
    where
        I: Iterator<Item = &'a Trade> + Clone,
    {
        Ok(vec![
            values::<UInt32Type, _>(rows.clone().map(|r| r.trade_id)),
            values::<UInt16Type, _>(rows.clone().map(|r| r.leg)),
            keys(rows.clone().map(|r| &r.key)),
            strings(rows.clone().map(|r| r.underlying.as_str())),
            optional_strings(rows.clone().map(|r| r.option_type.map(OptionType::name))),
            optional::<Int64Type, _>(rows.clone().map(|r| r.strike)),
            optional_dates(rows.clone().map(|r| r.expiry)),
            optional::<Int16Type, _>(rows.clone().map(|r| r.dte)),
            values::<Int64Type, _>(rows.clone().map(|r| r.entry_ts)),
            optional::<Int64Type, _>(rows.clone().map(|r| r.exit_ts)),
            dates(rows.clone().map(|r| r.entry_date)),
            values::<Int8Type, _>(rows.clone().map(|r| r.weekday.number())),
            values::<Int8Type, _>(rows.clone().map(|r| r.side.sign())),
            values::<Int64Type, _>(rows.clone().map(|r| r.quantity)),
            values::<Int64Type, _>(rows.clone().map(|r| r.entry_price)),
            optional::<Int64Type, _>(rows.clone().map(|r| r.exit_price)),
            optional::<Int64Type, _>(rows.clone().map(|r| r.gross_pnl)),
            optional::<Int64Type, _>(rows.clone().map(|r| r.spread_slippage)),
            nanos(rows.clone().map(|r| r.charges))?,
            nanos(rows.clone().map(|r| r.net_pnl))?,
            values::<Int64Type, _>(rows.clone().map(|r| r.mae)),
            values::<Int64Type, _>(rows.clone().map(|r| r.mfe)),
            optional::<Int32Type, _>(rows.clone().map(|r| r.holding_seconds)),
            strings(rows.clone().map(|r| r.exit_reason.name())),
            values::<Int16Type, _>(rows.clone().map(|r| r.re_entry_count)),
            values::<UInt32Type, _>(rows.clone().map(|r| r.entry_fill_id)),
            optional::<UInt32Type, _>(rows.clone().map(|r| r.exit_fill_id)),
            optional::<Int64Type, _>(rows.map(|r| r.vix_entry)),
        ])
    }

    pub fn read_trades(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (trade_id, leg, key, underlying) = (
            columns.u32(),
            columns.u16(),
            columns.strings(),
            columns.strings(),
        );
        let (option_type, strike, expiry, dte) = (
            columns.strings(),
            columns.i64(),
            columns.dates(),
            columns.i16(),
        );
        let (entry_ts, exit_ts, entry_date, weekday, side) = (
            columns.i64(),
            columns.i64(),
            columns.dates(),
            columns.i8(),
            columns.i8(),
        );
        let (quantity, entry_price, exit_price, gross, slippage) = (
            columns.i64(),
            columns.i64(),
            columns.i64(),
            columns.i64(),
            columns.i64(),
        );
        let (charges, net, mae, mfe, holding) = (
            columns.nanos(),
            columns.nanos(),
            columns.i64(),
            columns.i64(),
            columns.i32(),
        );
        let (exit_reason, re_entries, entry_fill, exit_fill, vix) = (
            columns.strings(),
            columns.i16(),
            columns.u32(),
            columns.u32(),
            columns.i64(),
        );
        (0..columns.rows())
            .map(|row| {
                let refused =
                    |column: &'static str, value: String| ResultsError::Value { column, value };
                let option_type = match text_at(option_type, row) {
                    None => None,
                    Some(name) => Some(
                        OptionType::from_name(name)
                            .ok_or_else(|| refused("option_type", name.to_string()))?,
                    ),
                };
                let expiry = at(expiry, row)
                    .map(|days| days_date("expiry", days))
                    .transpose()?;
                Ok(Trade {
                    trade_id: trade_id.value(row),
                    leg: leg.value(row),
                    key: key_at(key, row)?,
                    underlying: underlying.value(row).to_string(),
                    option_type,
                    strike: at(strike, row),
                    expiry,
                    dte: at(dte, row),
                    entry_ts: entry_ts.value(row),
                    exit_ts: at(exit_ts, row),
                    entry_date: days_date("entry_date", entry_date.value(row))?,
                    weekday: DayOfWeek::from_number(weekday.value(row))
                        .ok_or_else(|| refused("weekday", weekday.value(row).to_string()))?,
                    side: Side::from_sign(side.value(row))
                        .ok_or_else(|| refused("side", side.value(row).to_string()))?,
                    quantity: quantity.value(row),
                    entry_price: entry_price.value(row),
                    exit_price: at(exit_price, row),
                    gross_pnl: at(gross, row),
                    spread_slippage: at(slippage, row),
                    charges: at(charges, row),
                    net_pnl: at(net, row),
                    mae: mae.value(row),
                    mfe: mfe.value(row),
                    holding_seconds: at(holding, row),
                    exit_reason: FillReason::from_name(exit_reason.value(row)).ok_or_else(
                        || refused("exit_reason", exit_reason.value(row).to_string()),
                    )?,
                    re_entry_count: re_entries.value(row),
                    entry_fill_id: entry_fill.value(row),
                    exit_fill_id: at(exit_fill, row),
                    vix_entry: at(vix, row),
                })
            })
            .collect()
    }
}

impl Table for Trade {
    fn fields() -> Vec<Field> {
        Trade::trade_fields()
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        Trade::trade_columns(rows.iter())
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        Trade::read_trades(columns)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/trades.rs"]
mod tests;
