use super::ResultsError;
use super::daily::DailyRow;
use super::settings::{Settings, iso_date};
use super::table::{
    Columns, Table, at, bools, field, nano_type, nanos, optional, optional_strings, text_at,
};
use super::trades::Trade;
use arrow::array::ArrayRef;
use arrow::datatypes::{DataType, Field, Int64Type};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use time::Date;

pub const VIEW_DIR: &str = "view";
pub const VIEW_FILE: &str = "view.json";
pub const FILL_TICKS_FILE: &str = "fill_ticks.json";

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FillTicks {
    pub ticks: BTreeMap<u32, i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewDay {
    pub day: DailyRow,
    pub kept: bool,
    pub removed_by: Option<String>,
    pub pct_slippage: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewTrade {
    pub trade: Trade,
    pub pct_slippage: Option<i128>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RateUsed {
    pub id: i64,
    #[serde(with = "iso_date")]
    pub effective_from: Date,
    pub rate_ppb: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrategyVersion {
    pub strategy_id: String,
    pub version: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ViewRecord {
    pub settings: Settings,
    pub capital_paise: Option<i64>,
    pub risk_free_rates: Vec<RateUsed>,
    pub sessions_per_year: Option<f64>,
    pub kept_days: u32,
    pub removed_days: BTreeMap<String, u32>,
    pub gap_days: u32,
    pub strategy: StrategyVersion,
    pub ssp_core_version: String,
}

impl Table for ViewDay {
    fn fields() -> Vec<Field> {
        let mut fields = DailyRow::daily_fields();
        fields.extend([
            field("kept", DataType::Boolean, false),
            field("removed_by", DataType::Utf8, true),
            field("pct_slippage", DataType::Int64, true),
        ]);
        fields
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        let mut columns = DailyRow::daily_columns(rows.iter().map(|r| &r.day))?;
        columns.extend([
            bools(rows.iter().map(|r| r.kept)),
            optional_strings(rows.iter().map(|r| r.removed_by.as_deref())),
            optional::<Int64Type, _>(rows.iter().map(|r| r.pct_slippage)),
        ]);
        Ok(columns)
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let days = DailyRow::read_daily(columns)?;
        let (kept, removed_by, pct) = (columns.bools(), columns.strings(), columns.i64());
        Ok(days
            .into_iter()
            .enumerate()
            .map(|(row, day)| ViewDay {
                day,
                kept: kept.value(row),
                removed_by: text_at(removed_by, row).map(str::to_string),
                pct_slippage: at(pct, row),
            })
            .collect())
    }
}

impl Table for ViewTrade {
    fn fields() -> Vec<Field> {
        let mut fields = Trade::trade_fields();
        fields.push(field("pct_slippage", nano_type(), true));
        fields
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        let mut columns = Trade::trade_columns(rows.iter().map(|r| &r.trade))?;
        columns.push(nanos(rows.iter().map(|r| r.pct_slippage))?);
        Ok(columns)
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let trades = Trade::read_trades(columns)?;
        let pct = columns.nanos();
        Ok(trades
            .into_iter()
            .enumerate()
            .map(|(row, trade)| ViewTrade {
                trade,
                pct_slippage: at(pct, row),
            })
            .collect())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/view.rs"]
mod tests;
