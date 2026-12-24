use super::ResultsError;
use super::settings::DayOfWeek;
use super::table::{
    Columns, Table, at, dates, days_date, field, labels_type, optional, optional_strings, strings,
    text_at, values,
};
use arrow::array::{Array, ArrayRef, AsArray, MapBuilder, StringBuilder};
use arrow::datatypes::{DataType, Field, Int16Type, Int32Type, Int64Type};
use std::collections::BTreeMap;
use std::sync::Arc;
use time::Date;

pub const DAILY_FILE: &str = "daily.parquet";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DayStatus {
    Traded,
    NoTrade,
    NoData,
    AxisUntrusted,
    Filtered,
}

impl DayStatus {
    pub const ALL: [Self; 5] = [
        Self::Traded,
        Self::NoTrade,
        Self::NoData,
        Self::AxisUntrusted,
        Self::Filtered,
    ];

    pub fn name(self) -> &'static str {
        match self {
            Self::Traded => "traded",
            Self::NoTrade => "no_trade",
            Self::NoData => "no_data",
            Self::AxisUntrusted => "axis_untrusted",
            Self::Filtered => "filtered",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|status| status.name() == name)
    }

    pub fn is_gap(self) -> bool {
        matches!(self, Self::NoData | Self::AxisUntrusted)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DataSource {
    Store,
    Archive,
    Candles,
}

impl DataSource {
    pub fn name(self) -> &'static str {
        match self {
            Self::Store => "store",
            Self::Archive => "archive",
            Self::Candles => "candles",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        [Self::Store, Self::Archive, Self::Candles]
            .into_iter()
            .find(|source| source.name() == name)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DailyRow {
    pub date: Date,
    pub status: DayStatus,
    pub trades: i32,
    pub gross_pnl: Option<i64>,
    pub spread_slippage: Option<i64>,
    pub charges: Option<i64>,
    pub net_pnl: Option<i64>,
    pub max_open_profit: i64,
    pub max_open_loss: i64,
    pub max_profit_ts: Option<i64>,
    pub max_loss_ts: Option<i64>,
    pub dte_nearest: Option<i16>,
    pub weekday: DayOfWeek,
    pub first_entry_ts: Option<i64>,
    pub vix_open: Option<i64>,
    pub vix_entry: Option<i64>,
    pub vix_close: Option<i64>,
    pub regime_labels: BTreeMap<String, String>,
    pub spot_open: Option<i64>,
    pub spot_close: Option<i64>,
    pub gaps: i32,
    pub data_source: Option<DataSource>,
}

impl DailyRow {
    pub fn left_out(date: Date, status: DayStatus, dte_nearest: Option<i16>) -> Self {
        Self {
            date,
            status,
            trades: 0,
            gross_pnl: None,
            spread_slippage: None,
            charges: None,
            net_pnl: None,
            max_open_profit: 0,
            max_open_loss: 0,
            max_profit_ts: None,
            max_loss_ts: None,
            dte_nearest,
            weekday: DayOfWeek::of(date),
            first_entry_ts: None,
            vix_open: None,
            vix_entry: None,
            vix_close: None,
            regime_labels: BTreeMap::new(),
            spot_open: None,
            spot_close: None,
            gaps: 0,
            data_source: None,
        }
    }

    pub fn lost(self) -> Self {
        Self {
            status: DayStatus::NoData,
            trades: 0,
            gross_pnl: None,
            spread_slippage: None,
            charges: None,
            net_pnl: None,
            max_open_profit: 0,
            max_open_loss: 0,
            max_profit_ts: None,
            max_loss_ts: None,
            ..self
        }
    }

    pub fn is_lost(&self) -> bool {
        let read = self.data_source.is_some() && self.gross_pnl.is_none();
        self.status.is_gap() && (self.first_entry_ts.is_some() || read)
    }

    pub fn daily_fields() -> Vec<Field> {
        vec![
            field("date", DataType::Date32, false),
            field("status", DataType::Utf8, false),
            field("trades", DataType::Int32, false),
            field("gross_pnl", DataType::Int64, true),
            field("spread_slippage", DataType::Int64, true),
            field("charges", DataType::Int64, true),
            field("net_pnl", DataType::Int64, true),
            field("max_open_profit", DataType::Int64, false),
            field("max_open_loss", DataType::Int64, false),
            field("max_profit_ts", DataType::Int64, true),
            field("max_loss_ts", DataType::Int64, true),
            field("dte_nearest", DataType::Int16, true),
            field("weekday", DataType::Utf8, false),
            field("first_entry_ts", DataType::Int64, true),
            field("vix_open", DataType::Int64, true),
            field("vix_entry", DataType::Int64, true),
            field("vix_close", DataType::Int64, true),
            field("regime_labels", labels_type(), false),
            field("spot_open", DataType::Int64, true),
            field("spot_close", DataType::Int64, true),
            field("gaps", DataType::Int32, false),
            field("data_source", DataType::Utf8, true),
        ]
    }

    pub fn daily_columns<'a, I>(rows: I) -> Result<Vec<ArrayRef>, ResultsError>
    where
        I: Iterator<Item = &'a DailyRow> + Clone,
    {
        let mut labels = MapBuilder::new(None, StringBuilder::new(), StringBuilder::new())
            .with_values_field(Field::new("value", DataType::Utf8, false));
        for row in rows.clone() {
            for (kind, label) in &row.regime_labels {
                labels.keys().append_value(kind);
                labels.values().append_value(label);
            }
            labels.append(true)?;
        }
        Ok(vec![
            dates(rows.clone().map(|r| r.date)),
            strings(rows.clone().map(|r| r.status.name())),
            values::<Int32Type, _>(rows.clone().map(|r| r.trades)),
            optional::<Int64Type, _>(rows.clone().map(|r| r.gross_pnl)),
            optional::<Int64Type, _>(rows.clone().map(|r| r.spread_slippage)),
            optional::<Int64Type, _>(rows.clone().map(|r| r.charges)),
            optional::<Int64Type, _>(rows.clone().map(|r| r.net_pnl)),
            values::<Int64Type, _>(rows.clone().map(|r| r.max_open_profit)),
            values::<Int64Type, _>(rows.clone().map(|r| r.max_open_loss)),
            optional::<Int64Type, _>(rows.clone().map(|r| r.max_profit_ts)),
            optional::<Int64Type, _>(rows.clone().map(|r| r.max_loss_ts)),
            optional::<Int16Type, _>(rows.clone().map(|r| r.dte_nearest)),
            strings(rows.clone().map(|r| r.weekday.name())),
            optional::<Int64Type, _>(rows.clone().map(|r| r.first_entry_ts)),
            optional::<Int64Type, _>(rows.clone().map(|r| r.vix_open)),
            optional::<Int64Type, _>(rows.clone().map(|r| r.vix_entry)),
            optional::<Int64Type, _>(rows.clone().map(|r| r.vix_close)),
            Arc::new(labels.finish()),
            optional::<Int64Type, _>(rows.clone().map(|r| r.spot_open)),
            optional::<Int64Type, _>(rows.clone().map(|r| r.spot_close)),
            values::<Int32Type, _>(rows.clone().map(|r| r.gaps)),
            optional_strings(rows.map(|r| r.data_source.map(DataSource::name))),
        ])
    }

    pub fn read_daily(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (date, status, trades, gross, slippage, charges, net) = (
            columns.dates(),
            columns.strings(),
            columns.i32(),
            columns.i64(),
            columns.i64(),
            columns.i64(),
            columns.i64(),
        );
        let (open_profit, open_loss, profit_ts, loss_ts, dte, weekday) = (
            columns.i64(),
            columns.i64(),
            columns.i64(),
            columns.i64(),
            columns.i16(),
            columns.strings(),
        );
        let (first_entry, vix_open, vix_entry, vix_close, labels) = (
            columns.i64(),
            columns.i64(),
            columns.i64(),
            columns.i64(),
            columns.labels(),
        );
        let (spot_open, spot_close, gaps, source) = (
            columns.i64(),
            columns.i64(),
            columns.i32(),
            columns.strings(),
        );
        (0..columns.rows())
            .map(|row| {
                let refused = |column: &'static str, value: &str| ResultsError::Value {
                    column,
                    value: value.to_string(),
                };
                let entries = labels.value(row);
                let kinds = entries.column(0).as_string::<i32>();
                let names = entries.column(1).as_string::<i32>();
                let regime_labels = (0..entries.len())
                    .map(|entry| {
                        (
                            kinds.value(entry).to_string(),
                            names.value(entry).to_string(),
                        )
                    })
                    .collect();
                let data_source = match text_at(source, row) {
                    None => None,
                    Some(name) => Some(
                        DataSource::from_name(name).ok_or_else(|| refused("data_source", name))?,
                    ),
                };
                Ok(DailyRow {
                    date: days_date("date", date.value(row))?,
                    status: DayStatus::from_name(status.value(row))
                        .ok_or_else(|| refused("status", status.value(row)))?,
                    trades: trades.value(row),
                    gross_pnl: at(gross, row),
                    spread_slippage: at(slippage, row),
                    charges: at(charges, row),
                    net_pnl: at(net, row),
                    max_open_profit: open_profit.value(row),
                    max_open_loss: open_loss.value(row),
                    max_profit_ts: at(profit_ts, row),
                    max_loss_ts: at(loss_ts, row),
                    dte_nearest: at(dte, row),
                    weekday: DayOfWeek::from_name(weekday.value(row))
                        .ok_or_else(|| refused("weekday", weekday.value(row)))?,
                    first_entry_ts: at(first_entry, row),
                    vix_open: at(vix_open, row),
                    vix_entry: at(vix_entry, row),
                    vix_close: at(vix_close, row),
                    regime_labels,
                    spot_open: at(spot_open, row),
                    spot_close: at(spot_close, row),
                    gaps: gaps.value(row),
                    data_source,
                })
            })
            .collect()
    }
}

impl Table for DailyRow {
    fn fields() -> Vec<Field> {
        DailyRow::daily_fields()
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        DailyRow::daily_columns(rows.iter())
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        DailyRow::read_daily(columns)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/daily.rs"]
mod tests;
