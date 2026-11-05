use super::{Moment, Reason, Row};
use crate::results::ResultsError;
use crate::results::table::{
    Columns, Table, at, dates, days_date, field, optional, optional_strings, strings,
};
use arrow::array::{Array, ArrayRef, StringArray};
use arrow::datatypes::{DataType, Field, Float64Type, Int64Type, UInt32Type};

pub const SMILE_FILE: &str = "smile.parquet";

const FLOATS: [&str; 2] = ["forward_paise", "years"];
const MEASURES: [&str; 6] = [
    "iv_atm",
    "iv_call_25",
    "iv_put_25",
    "risk_reversal",
    "butterfly",
    "slope",
];

fn float(name: &str) -> Field {
    field(name, DataType::Float64, true)
}

fn moment_at(column: &StringArray, row: usize) -> Result<Moment, ResultsError> {
    let name = column.value(row);
    Moment::from_name(name).ok_or_else(|| ResultsError::Value {
        column: "moment",
        value: name.to_string(),
    })
}

fn reason_at(column: &StringArray, row: usize) -> Result<Option<Reason>, ResultsError> {
    if column.is_null(row) {
        return Ok(None);
    }
    let name = column.value(row);
    Reason::from_name(name)
        .map(Some)
        .ok_or_else(|| ResultsError::Value {
            column: "unknown",
            value: name.to_string(),
        })
}

impl Table for Row {
    fn fields() -> Vec<Field> {
        let mut fields = vec![
            field("date", DataType::Date32, false),
            field("moment", DataType::Utf8, false),
            field("ts", DataType::Int64, true),
        ];
        fields.extend(FLOATS.map(float));
        fields.extend(MEASURES.map(float));
        fields.extend([
            field("slope_strikes", DataType::UInt32, true),
            field("risk_free_rate_id", DataType::Int64, true),
            field("unknown", DataType::Utf8, true),
        ]);
        fields
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        let of = |pick: fn(&Self) -> Option<f64>| optional::<Float64Type, _>(rows.iter().map(pick));
        Ok(vec![
            dates(rows.iter().map(|row| row.date)),
            strings(rows.iter().map(|row| row.moment.name())),
            optional::<Int64Type, _>(rows.iter().map(|row| row.ts)),
            of(|row| row.forward_paise),
            of(|row| row.years),
            of(|row| row.iv_atm),
            of(|row| row.iv_call_25),
            of(|row| row.iv_put_25),
            of(|row| row.risk_reversal),
            of(|row| row.butterfly),
            of(|row| row.slope),
            optional::<UInt32Type, _>(rows.iter().map(|row| row.slope_strikes)),
            optional::<Int64Type, _>(rows.iter().map(|row| row.risk_free_rate_id)),
            optional_strings(rows.iter().map(|row| row.unknown.map(Reason::name))),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let date = columns.dates();
        let moment = columns.strings();
        let ts = columns.i64();
        let [forward, years, atm, call, put, reversal, butterfly, slope] =
            std::array::from_fn(|_| columns.primitive::<Float64Type>());
        let (strikes, rate, unknown) = (columns.u32(), columns.i64(), columns.strings());
        (0..date.len())
            .map(|row| {
                Ok(Self {
                    date: days_date("date", date.value(row))?,
                    moment: moment_at(moment, row)?,
                    ts: at(ts, row),
                    forward_paise: at(forward, row),
                    years: at(years, row),
                    risk_free_rate_id: at(rate, row),
                    iv_atm: at(atm, row),
                    iv_call_25: at(call, row),
                    iv_put_25: at(put, row),
                    risk_reversal: at(reversal, row),
                    butterfly: at(butterfly, row),
                    slope: at(slope, row),
                    slope_strikes: at(strikes, row),
                    unknown: reason_at(unknown, row)?,
                })
            })
            .collect()
    }
}
