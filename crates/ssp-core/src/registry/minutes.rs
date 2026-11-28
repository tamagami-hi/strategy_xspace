use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::clock::unix_second;
use crate::exchange::{UnderlyingKind, exchange_of};
use crate::expr::MinuteSeries;
use crate::greeks::frame_pricing;
use crate::registry::market::MarketError;
use crate::registry::table::Registry;
use crate::results::ResultsError;
use crate::results::table::{
    Columns, Table, at, dates, days_date, field, optional, read_table, values, write_table,
};
use crate::tables::{RiskFreeRateRow, Segment, SessionRow, session_in_force};
use crate::view::bars::BAR_ORIGIN;
use crate::view::vwap::MINUTE;
use crate::view::{Holds, Snapshot, View};
use arrow::array::ArrayRef;
use arrow::datatypes::{DataType, Float64Type, Int64Type, UInt16Type};
use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::Date;

pub const MINUTES_FOLDER: &str = "market/minutes";

#[derive(Debug, Clone, Copy)]
pub struct Pricing<'a> {
    pub rates: &'a [RiskFreeRateRow],
    pub sessions: &'a [SessionRow],
}

#[derive(Debug, Clone, PartialEq)]
pub struct MinuteRow {
    pub date: Date,
    pub minute: u16,
    pub spot: Option<i64>,
    pub atm_straddle: Option<i64>,
    pub min_straddle: Option<i64>,
    pub atm_iv: Option<f64>,
}

impl MinuteRow {
    pub fn value(&self, series: MinuteSeries) -> Option<f64> {
        let paise = |value: Option<i64>| value.map(|paise| paise as f64);
        match series {
            MinuteSeries::Spot => paise(self.spot),
            MinuteSeries::AtmStraddle => paise(self.atm_straddle),
            MinuteSeries::MinStraddle => paise(self.min_straddle),
            MinuteSeries::AtmIv => self.atm_iv,
        }
    }
}

impl Table for MinuteRow {
    fn fields() -> Vec<arrow::datatypes::Field> {
        vec![
            field("date", DataType::Date32, false),
            field("minute", DataType::UInt16, false),
            field("spot", DataType::Int64, true),
            field("atm_straddle", DataType::Int64, true),
            field("min_straddle", DataType::Int64, true),
            field("atm_iv", DataType::Float64, true),
        ]
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        let rows = rows.iter();
        Ok(vec![
            dates(rows.clone().map(|row| row.date)),
            values::<UInt16Type, _>(rows.clone().map(|row| row.minute)),
            optional::<Int64Type, _>(rows.clone().map(|row| row.spot)),
            optional::<Int64Type, _>(rows.clone().map(|row| row.atm_straddle)),
            optional::<Int64Type, _>(rows.clone().map(|row| row.min_straddle)),
            optional::<Float64Type, _>(rows.map(|row| row.atm_iv)),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (date, minute, spot) = (columns.dates(), columns.u16(), columns.i64());
        let (atm, cheapest) = (columns.i64(), columns.i64());
        let iv = columns.primitive::<Float64Type>();
        (0..columns.rows())
            .map(|row| {
                Ok(MinuteRow {
                    date: days_date("date", date.value(row))?,
                    minute: minute.value(row),
                    spot: at(spot, row),
                    atm_straddle: at(atm, row),
                    min_straddle: at(cheapest, row),
                    atm_iv: at(iv, row),
                })
            })
            .collect()
    }
}

pub fn minutes_file(data: &Path, underlying: Underlying) -> PathBuf {
    data.join(MINUTES_FOLDER)
        .join(format!("{}.parquet", underlying.name()))
}

pub fn session_minutes(sessions: &[SessionRow], underlying: &str, date: Date) -> Option<u16> {
    let exchange = exchange_of(UnderlyingKind::Index, underlying)?;
    let row = session_in_force(sessions, exchange, Segment::Fo, date)?;
    let seconds = (row.close - BAR_ORIGIN).whole_seconds();
    let minutes = seconds.checked_add(MINUTE as i64 - 1)? / MINUTE as i64;
    u16::try_from(minutes).ok().filter(|minutes| *minutes > 0)
}

pub fn series_value(
    snapshot: &Snapshot<'_>,
    series: MinuteSeries,
    pricing: Pricing<'_>,
) -> Option<f64> {
    let paise = |value: i64| value as f64;
    match series {
        MinuteSeries::Spot => snapshot.spot().map(paise),
        MinuteSeries::AtmStraddle => snapshot.straddle(snapshot.atm()?).map(paise),
        MinuteSeries::MinStraddle => snapshot
            .cheapest_straddle()
            .map(|(_, premium)| paise(premium)),
        MinuteSeries::AtmIv => {
            let priced = frame_pricing(snapshot, pricing.rates, pricing.sessions).ok()?;
            priced.atm_iv(snapshot)
        }
    }
}

pub fn minute_value<D: Holds>(
    view: &View<'_, D>,
    series: MinuteSeries,
    start: u64,
    pricing: Pricing<'_>,
) -> Option<f64> {
    view.captured_in(start, start + MINUTE)
        .rev()
        .find_map(|snapshot| series_value(&snapshot, series, pricing))
}

pub fn minute_rows(day: &Arc<DayColumns>, pricing: Pricing<'_>) -> Vec<MinuteRow> {
    let (date, underlying) = (day.date(), day.underlying());
    let Some(minutes) = session_minutes(pricing.sessions, underlying.name(), date) else {
        return Vec::new();
    };
    let ids = Registry::default();
    let mut view = View::new(Arc::clone(day), &ids);
    if let Some(last) = day.len().checked_sub(1) {
        view.advance(day.second(last));
    }
    let origin = unix_second(date, BAR_ORIGIN);
    let trusted = !day.axis_untrusted();
    (0..minutes)
        .map(|minute| {
            let start = origin + u64::from(minute) * MINUTE;
            let value = |series| minute_value(&view, series, start, pricing);
            let option = |series| value(series).filter(|_| trusted);
            let paise = |value: Option<f64>| value.map(|paise| paise as i64);
            MinuteRow {
                date,
                minute,
                spot: paise(value(MinuteSeries::Spot)),
                atm_straddle: paise(option(MinuteSeries::AtmStraddle)),
                min_straddle: paise(option(MinuteSeries::MinStraddle)),
                atm_iv: option(MinuteSeries::AtmIv),
            }
        })
        .collect()
}

pub fn earlier_days(
    rows: &[MinuteRow],
    today: Date,
    series: MinuteSeries,
    days: usize,
) -> Option<Vec<Vec<Option<f64>>>> {
    let mut found = Vec::with_capacity(days);
    let mut end = rows.partition_point(|row| row.date < today);
    while found.len() < days && end > 0 {
        let date = rows[end - 1].date;
        let start = rows[..end].partition_point(|row| row.date < date);
        let day = &rows[start..end];
        let width = day.iter().map(|row| usize::from(row.minute) + 1).max()?;
        let mut held = vec![None; width];
        for row in day {
            held[usize::from(row.minute)] = row.value(series);
        }
        found.push(held);
        end = start;
    }
    found.reverse();
    (found.len() == days).then_some(found)
}

pub fn merge_minutes(path: &Path, rows: Vec<MinuteRow>) -> Result<PathBuf, MarketError> {
    let table = |error| MarketError::Table(path.to_path_buf(), error);
    let replaced: BTreeSet<Date> = rows.iter().map(|row| row.date).collect();
    let mut merged: Vec<MinuteRow> = match path.exists() {
        true => read_table::<MinuteRow>(path).map_err(table)?,
        false => Vec::new(),
    };
    merged.retain(|row| !replaced.contains(&row.date));
    merged.extend(rows);
    merged.sort_by_key(|row| (row.date, row.minute));
    let folder = path.parent().expect("a minutes file sits in its folder");
    fs::create_dir_all(folder).map_err(|error| MarketError::Io(folder.to_path_buf(), error))?;
    let partial = path.with_extension("parquet.partial");
    write_table(&partial, &merged).map_err(|error| MarketError::Table(partial.clone(), error))?;
    fs::rename(&partial, path).map_err(|error| MarketError::Io(path.to_path_buf(), error))?;
    Ok(path.to_path_buf())
}

pub fn read_minutes(path: &Path) -> Result<Vec<MinuteRow>, ResultsError> {
    let mut rows = read_table::<MinuteRow>(path)?;
    rows.sort_by_key(|row| (row.date, row.minute));
    Ok(rows)
}

pub fn dates_held(path: &Path) -> Result<BTreeSet<Date>, ResultsError> {
    Ok(read_table::<MinuteRow>(path)?
        .into_iter()
        .map(|row| row.date)
        .collect())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/minutes.rs"]
mod tests;
