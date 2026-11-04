use super::ResultsError;
use super::table::{Columns, Table, dates, days_date, field, values};
use arrow::array::ArrayRef;
use arrow::datatypes::{DataType, Field, Int64Type};
use time::Date;

pub const PATH_FILE: &str = "path.parquet";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stretch {
    pub date: Date,
    pub from_ts: i64,
    pub seconds: i64,
    pub low: i64,
    pub high: i64,
    pub fall: i64,
    pub last: i64,
}

impl Stretch {
    fn starting(date: Date, ts: i64, equity: i64) -> Self {
        Self {
            date,
            from_ts: ts,
            seconds: 1,
            low: equity,
            high: equity,
            fall: 0,
            last: equity,
        }
    }

    fn walked_to(self, equity: i64) -> Self {
        let high = self.high.max(equity);
        Self {
            seconds: self.seconds + 1,
            low: self.low.min(equity),
            high,
            fall: self.fall.max(high.saturating_sub(equity)),
            last: equity,
            ..self
        }
    }
}

#[derive(Debug, Default)]
pub struct SecondPath {
    done: Vec<Stretch>,
    walking: Option<Stretch>,
}

impl SecondPath {
    pub fn push(&mut self, date: Date, ts: i64, equity: i64, filled: bool) {
        self.walking = Some(match self.walking {
            Some(stretch) if stretch.date == date && !filled => stretch.walked_to(equity),
            walking => {
                self.done.extend(walking);
                Stretch::starting(date, ts, equity)
            }
        });
    }

    pub fn finish(mut self) -> Vec<Stretch> {
        self.done.extend(self.walking);
        self.done
    }
}

impl Table for Stretch {
    fn fields() -> Vec<Field> {
        vec![
            field("date", DataType::Date32, false),
            field("from_ts", DataType::Int64, false),
            field("seconds", DataType::Int64, false),
            field("low", DataType::Int64, false),
            field("high", DataType::Int64, false),
            field("fall", DataType::Int64, false),
            field("last", DataType::Int64, false),
        ]
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        Ok(vec![
            dates(rows.iter().map(|r| r.date)),
            values::<Int64Type, _>(rows.iter().map(|r| r.from_ts)),
            values::<Int64Type, _>(rows.iter().map(|r| r.seconds)),
            values::<Int64Type, _>(rows.iter().map(|r| r.low)),
            values::<Int64Type, _>(rows.iter().map(|r| r.high)),
            values::<Int64Type, _>(rows.iter().map(|r| r.fall)),
            values::<Int64Type, _>(rows.iter().map(|r| r.last)),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (date, from_ts, seconds, low, high, fall, last) = (
            columns.dates(),
            columns.i64(),
            columns.i64(),
            columns.i64(),
            columns.i64(),
            columns.i64(),
            columns.i64(),
        );
        (0..columns.rows())
            .map(|row| {
                Ok(Stretch {
                    date: days_date("date", date.value(row))?,
                    from_ts: from_ts.value(row),
                    seconds: seconds.value(row),
                    low: low.value(row),
                    high: high.value(row),
                    fall: fall.value(row),
                    last: last.value(row),
                })
            })
            .collect()
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/results/path.rs"]
mod tests;
