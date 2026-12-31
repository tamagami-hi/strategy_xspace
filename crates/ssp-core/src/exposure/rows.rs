use crate::results::ResultsError;
use crate::results::settings::iso_date;
use crate::results::table::{
    Columns, Table, at, dates, days_date, field, optional, optional_strings, strings, text_at,
    values,
};
use crate::tables::RiskFreeRateRow;
use arrow::array::ArrayRef;
use arrow::datatypes::{DataType, Field, Float64Type, Int32Type, Int64Type, UInt32Type};
use serde::{Deserialize, Serialize};
use time::Date;

pub const ATTRIBUTION_FILE: &str = "attribution.parquet";
pub const BOOK_FILE: &str = "book.parquet";
pub const RECORD_FILE: &str = "attribution.json";
pub const CONVENTION: &str = "sticky_strike";
pub const BY_THE_CALENDAR: &str = "calendar";
pub const BY_THE_CLOCK: &str = "market_clock";
pub const FILL: &str = "fill";
pub const DAY_END: &str = "day_end";

const PAISE_COLUMNS: [&str; 7] = [
    "delta",
    "gamma",
    "theta",
    "vega",
    "execution",
    "residual",
    "unread",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttributionRow {
    pub date: Date,
    pub gross_pnl: Option<i64>,
    pub delta: Option<i64>,
    pub gamma: Option<i64>,
    pub theta: Option<i64>,
    pub vega: Option<i64>,
    pub execution: Option<i64>,
    pub residual: Option<i64>,
    pub unread: Option<i64>,
    pub pct_slippage: Option<i64>,
    pub charges: Option<i64>,
    pub net_pnl: Option<i64>,
    pub reads: i32,
    pub reads_unknown: i32,
    pub longest_step_seconds: i32,
    pub risk_free_rate_id: Option<i64>,
    pub unknown: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BookRow {
    pub ts: i64,
    pub date: Date,
    pub kind: String,
    pub fill_id: Option<u32>,
    pub open_legs: i32,
    pub unknown_legs: i32,
    pub delta: Option<f64>,
    pub gamma: Option<f64>,
    pub theta: Option<f64>,
    pub vega: Option<f64>,
    pub forward_paise: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct RateRead {
    pub id: i64,
    #[serde(with = "iso_date")]
    pub effective_from: Date,
    pub rate_ppb: i64,
}

impl From<&RiskFreeRateRow> for RateRead {
    fn from(row: &RiskFreeRateRow) -> Self {
        Self {
            id: row.id,
            effective_from: row.effective_from,
            rate_ppb: row.rate_ppb,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttributionRecord {
    pub view: String,
    pub step_seconds: u64,
    pub convention: String,
    pub time_basis: String,
    pub days_held: u32,
    pub days_read: u32,
    pub days_unknown: u32,
    pub risk_free_rates: Vec<RateRead>,
    pub ssp_core_version: String,
}

fn money(name: &str) -> Field {
    field(name, DataType::Int64, true)
}

impl Table for AttributionRow {
    fn fields() -> Vec<Field> {
        let mut fields = vec![field("date", DataType::Date32, false), money("gross_pnl")];
        fields.extend(PAISE_COLUMNS.map(money));
        fields.extend(["pct_slippage", "charges", "net_pnl"].map(money));
        fields.extend([
            field("reads", DataType::Int32, false),
            field("reads_unknown", DataType::Int32, false),
            field("longest_step_seconds", DataType::Int32, false),
            field("risk_free_rate_id", DataType::Int64, true),
            field("unknown", DataType::Utf8, true),
        ]);
        fields
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        let of = |pick: fn(&Self) -> Option<i64>| optional::<Int64Type, _>(rows.iter().map(pick));
        Ok(vec![
            dates(rows.iter().map(|row| row.date)),
            of(|row| row.gross_pnl),
            of(|row| row.delta),
            of(|row| row.gamma),
            of(|row| row.theta),
            of(|row| row.vega),
            of(|row| row.execution),
            of(|row| row.residual),
            of(|row| row.unread),
            of(|row| row.pct_slippage),
            of(|row| row.charges),
            of(|row| row.net_pnl),
            values::<Int32Type, _>(rows.iter().map(|row| row.reads)),
            values::<Int32Type, _>(rows.iter().map(|row| row.reads_unknown)),
            values::<Int32Type, _>(rows.iter().map(|row| row.longest_step_seconds)),
            of(|row| row.risk_free_rate_id),
            optional_strings(rows.iter().map(|row| row.unknown.as_deref())),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let date = columns.dates();
        let [
            gross,
            delta,
            gamma,
            theta,
            vega,
            execution,
            residual,
            unread,
            pct,
            charges,
            net,
        ] = std::array::from_fn(|_| columns.i64());
        let (reads, reads_unknown, longest) = (columns.i32(), columns.i32(), columns.i32());
        let rate = columns.i64();
        let unknown = columns.strings();
        (0..date.len())
            .map(|row| {
                Ok(Self {
                    date: days_date("date", date.value(row))?,
                    gross_pnl: at(gross, row),
                    delta: at(delta, row),
                    gamma: at(gamma, row),
                    theta: at(theta, row),
                    vega: at(vega, row),
                    execution: at(execution, row),
                    residual: at(residual, row),
                    unread: at(unread, row),
                    pct_slippage: at(pct, row),
                    charges: at(charges, row),
                    net_pnl: at(net, row),
                    reads: reads.value(row),
                    reads_unknown: reads_unknown.value(row),
                    longest_step_seconds: longest.value(row),
                    risk_free_rate_id: at(rate, row),
                    unknown: text_at(unknown, row).map(str::to_string),
                })
            })
            .collect()
    }
}

impl Table for BookRow {
    fn fields() -> Vec<Field> {
        let real = |name| field(name, DataType::Float64, true);
        vec![
            field("ts", DataType::Int64, false),
            field("date", DataType::Date32, false),
            field("kind", DataType::Utf8, false),
            field("fill_id", DataType::UInt32, true),
            field("open_legs", DataType::Int32, false),
            field("unknown_legs", DataType::Int32, false),
            real("delta"),
            real("gamma"),
            real("theta"),
            real("vega"),
            real("forward_paise"),
        ]
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        let real =
            |pick: fn(&Self) -> Option<f64>| optional::<Float64Type, _>(rows.iter().map(pick));
        Ok(vec![
            values::<Int64Type, _>(rows.iter().map(|row| row.ts)),
            dates(rows.iter().map(|row| row.date)),
            strings(rows.iter().map(|row| row.kind.as_str())),
            optional::<UInt32Type, _>(rows.iter().map(|row| row.fill_id)),
            values::<Int32Type, _>(rows.iter().map(|row| row.open_legs)),
            values::<Int32Type, _>(rows.iter().map(|row| row.unknown_legs)),
            real(|row| row.delta),
            real(|row| row.gamma),
            real(|row| row.theta),
            real(|row| row.vega),
            real(|row| row.forward_paise),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (ts, date, kind) = (columns.i64(), columns.dates(), columns.strings());
        let (fill, open, unknown) = (columns.u32(), columns.i32(), columns.i32());
        let [delta, gamma, theta, vega, forward] =
            std::array::from_fn(|_| columns.primitive::<Float64Type>());
        (0..ts.len())
            .map(|row| {
                Ok(Self {
                    ts: ts.value(row),
                    date: days_date("date", date.value(row))?,
                    kind: kind.value(row).to_string(),
                    fill_id: at(fill, row),
                    open_legs: open.value(row),
                    unknown_legs: unknown.value(row),
                    delta: at(delta, row),
                    gamma: at(gamma, row),
                    theta: at(theta, row),
                    vega: at(vega, row),
                    forward_paise: at(forward, row),
                })
            })
            .collect()
    }
}
