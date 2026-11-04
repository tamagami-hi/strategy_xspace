use super::ResultsError;
use super::path::{SecondPath, Stretch};
use super::table::{Columns, Table, dates, days_date, field, values};
use arrow::array::ArrayRef;
use arrow::datatypes::{DataType, Field, Int16Type, Int64Type};
use time::Date;

pub const EQUITY_FILE: &str = "equity.parquet";
const MINUTE_MS: i64 = 60_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EquityPoint {
    pub ts: i64,
    pub date: Date,
    pub realised: i64,
    pub unrealised: i64,
    pub equity: i64,
    pub open_positions: i16,
}

#[derive(Debug, Default)]
pub struct EquityCurve {
    kept: Vec<EquityPoint>,
    latest: Option<EquityPoint>,
    path: SecondPath,
}

impl EquityCurve {
    pub fn push(&mut self, point: EquityPoint, filled: bool) {
        self.path.push(point.date, point.ts, point.equity, filled);
        let first_of_day = self.latest.is_none_or(|latest| latest.date != point.date);
        let new_minute = self
            .latest
            .is_none_or(|latest| latest.ts.div_euclid(MINUTE_MS) != point.ts.div_euclid(MINUTE_MS));
        if first_of_day || new_minute {
            self.keep_latest();
        }
        self.latest = Some(point);
        if first_of_day || filled {
            self.keep_latest();
        }
    }

    pub fn finish(mut self) -> (Vec<EquityPoint>, Vec<Stretch>) {
        self.keep_latest();
        (self.kept, self.path.finish())
    }

    fn keep_latest(&mut self) {
        if let Some(latest) = self.latest
            && self.kept.last().is_none_or(|kept| kept.ts != latest.ts)
        {
            self.kept.push(latest);
        }
    }
}

impl Table for EquityPoint {
    fn fields() -> Vec<Field> {
        vec![
            field("ts", DataType::Int64, false),
            field("date", DataType::Date32, false),
            field("realised", DataType::Int64, false),
            field("unrealised", DataType::Int64, false),
            field("equity", DataType::Int64, false),
            field("open_positions", DataType::Int16, false),
        ]
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        Ok(vec![
            values::<Int64Type, _>(rows.iter().map(|r| r.ts)),
            dates(rows.iter().map(|r| r.date)),
            values::<Int64Type, _>(rows.iter().map(|r| r.realised)),
            values::<Int64Type, _>(rows.iter().map(|r| r.unrealised)),
            values::<Int64Type, _>(rows.iter().map(|r| r.equity)),
            values::<Int16Type, _>(rows.iter().map(|r| r.open_positions)),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (ts, date, realised, unrealised, equity, open) = (
            columns.i64(),
            columns.dates(),
            columns.i64(),
            columns.i64(),
            columns.i64(),
            columns.i16(),
        );
        (0..columns.rows())
            .map(|row| {
                Ok(EquityPoint {
                    ts: ts.value(row),
                    date: days_date("date", date.value(row))?,
                    realised: realised.value(row),
                    unrealised: unrealised.value(row),
                    equity: equity.value(row),
                    open_positions: open.value(row),
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/equity.rs"]
mod tests;
