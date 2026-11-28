use crate::archive::chain::columns::{Column, PriceField};
use crate::archive::chain::day::DayColumns;
use crate::archive::error::DayError;
use crate::archive::layout::Underlying;
use crate::clock::{opening_frames, session_frames};
use crate::exchange::{UnderlyingKind, exchange_of};
use crate::greeks::frame_pricing;
use crate::registry::minutes::{MinuteRow, Pricing, merge_minutes, minute_rows, minutes_file};
use crate::registry::register::SourceDay;
use crate::registry::table::Registry;
use crate::results::ResultsError;
use crate::results::table::{
    Columns, Table, at, dates, days_date, field, optional, read_table, write_table,
};
use crate::tables::{RiskFreeRateRow, Segment, SessionRow, session_in_force};
use crate::view::View;
use arrow::array::ArrayRef;
use arrow::datatypes::{DataType, Field, Float64Type, Int64Type};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use time::Date;

pub const MARKET_FOLDER: &str = "market/daily";
const NIFTY: &str = "NIFTY";
const QUOTES: [Column; 3] = [
    Column::Price(PriceField::Ltp),
    Column::Price(PriceField::Bid),
    Column::Price(PriceField::Ask),
];

#[derive(Debug, Clone, PartialEq)]
pub struct MarketRow {
    pub date: Date,
    pub spot_open: Option<i64>,
    pub spot_close: Option<i64>,
    pub vix_open: Option<i64>,
    pub vix_close: Option<i64>,
    pub realised_var_1s: Option<f64>,
    pub atm_iv_open: Option<f64>,
    pub atm_iv_close: Option<f64>,
}

#[derive(Debug, thiserror::Error)]
pub enum MarketError {
    #[error("{underlying} {date}: {error}")]
    Day {
        underlying: String,
        date: Date,
        error: DayError,
    },
    #[error("{0}: {1}")]
    Table(PathBuf, ResultsError),
    #[error("{0}: {1}")]
    Io(PathBuf, std::io::Error),
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MarketWritten {
    pub files: Vec<PathBuf>,
    pub rows: u64,
    pub minute_rows: u64,
}

impl Table for MarketRow {
    fn fields() -> Vec<Field> {
        vec![
            field("date", DataType::Date32, false),
            field("spot_open", DataType::Int64, true),
            field("spot_close", DataType::Int64, true),
            field("vix_open", DataType::Int64, true),
            field("vix_close", DataType::Int64, true),
            field("realised_var_1s", DataType::Float64, true),
            field("atm_iv_open", DataType::Float64, true),
            field("atm_iv_close", DataType::Float64, true),
        ]
    }

    fn columns(rows: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        let rows = rows.iter();
        Ok(vec![
            dates(rows.clone().map(|row| row.date)),
            optional::<Int64Type, _>(rows.clone().map(|row| row.spot_open)),
            optional::<Int64Type, _>(rows.clone().map(|row| row.spot_close)),
            optional::<Int64Type, _>(rows.clone().map(|row| row.vix_open)),
            optional::<Int64Type, _>(rows.clone().map(|row| row.vix_close)),
            optional::<Float64Type, _>(rows.clone().map(|row| row.realised_var_1s)),
            optional::<Float64Type, _>(rows.clone().map(|row| row.atm_iv_open)),
            optional::<Float64Type, _>(rows.map(|row| row.atm_iv_close)),
        ])
    }

    fn rows(columns: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        let (date, spot_open, spot_close) = (columns.dates(), columns.i64(), columns.i64());
        let (vix_open, vix_close) = (columns.i64(), columns.i64());
        let variance = columns.primitive::<Float64Type>();
        let (iv_open, iv_close) = (
            columns.primitive::<Float64Type>(),
            columns.primitive::<Float64Type>(),
        );
        (0..columns.rows())
            .map(|row| {
                Ok(MarketRow {
                    date: days_date("date", date.value(row))?,
                    spot_open: at(spot_open, row),
                    spot_close: at(spot_close, row),
                    vix_open: at(vix_open, row),
                    vix_close: at(vix_close, row),
                    realised_var_1s: at(variance, row),
                    atm_iv_open: at(iv_open, row),
                    atm_iv_close: at(iv_close, row),
                })
            })
            .collect()
    }
}

pub fn market_file(data: &Path, underlying: Underlying) -> PathBuf {
    data.join(MARKET_FOLDER)
        .join(format!("{}.parquet", underlying.name()))
}

pub fn market_row(
    day: &Arc<DayColumns>,
    vix: Option<&DayColumns>,
    sessions: &[SessionRow],
    rates: &[RiskFreeRateRow],
) -> MarketRow {
    let mut row = MarketRow {
        date: day.date(),
        spot_open: None,
        spot_close: None,
        vix_open: None,
        vix_close: None,
        realised_var_1s: None,
        atm_iv_open: None,
        atm_iv_close: None,
    };
    let Some(exchange) = exchange_of(UnderlyingKind::Index, day.underlying().name()) else {
        return row;
    };
    let Some(session) = session_in_force(sessions, exchange, Segment::Fo, day.date()) else {
        return row;
    };
    let inside = session_frames(day, session.open, session.close);
    let (first, last) = match inside.is_empty() {
        true => (None, None),
        false => (Some(inside.start), Some(inside.end - 1)),
    };
    let opening = opening_frames(day, inside.clone());
    row.spot_open = first.and_then(|frame| day.spot(frame));
    row.spot_close = last.and_then(|frame| day.spot(frame));
    if let Some(vix) = vix {
        let window = session_frames(vix, session.open, session.close);
        if !window.is_empty() {
            row.vix_open = vix.vix(window.start);
            row.vix_close = vix.vix(window.end - 1);
        }
    }
    row.realised_var_1s = realised_variance(day, inside);
    let ids = Registry::default();
    let mut view = View::new(Arc::clone(day), &ids);
    let mut atm_iv = |frame: usize| -> Option<f64> {
        view.advance(day.second(frame));
        let chain = view.latest()?;
        frame_pricing(&chain, rates, sessions).ok()?.atm_iv(&chain)
    };
    row.atm_iv_open = opening.into_iter().find_map(&mut atm_iv);
    row.atm_iv_close = last.and_then(atm_iv);
    row
}

fn realised_variance(day: &DayColumns, inside: std::ops::Range<usize>) -> Option<f64> {
    let mut sum = None;
    for frame in inside.start..inside.end.saturating_sub(1) {
        let next = frame + 1;
        if day.second(next) != day.second(frame) + 1 {
            continue;
        }
        if let (Some(from), Some(to)) = (day.spot(frame), day.spot(next)) {
            let step = (to as f64 / from as f64).ln();
            *sum.get_or_insert(0.0) += step * step;
        }
    }
    sum
}

pub fn write_market_days(
    archive: &Path,
    data: &Path,
    days: &[SourceDay],
    sessions: &[SessionRow],
    rates: &[RiskFreeRateRow],
) -> Result<MarketWritten, MarketError> {
    let mut by_underlying: BTreeMap<Underlying, (Vec<MarketRow>, Vec<MinuteRow>)> = BTreeMap::new();
    let pricing = Pricing { rates, sessions };
    let nifty = Underlying::from_name(NIFTY);
    for source in days {
        let opened = |underlying: Underlying, columns: &[Column]| {
            DayColumns::open(archive, underlying, source.date, columns).map_err(|error| {
                MarketError::Day {
                    underlying: underlying.name().to_string(),
                    date: source.date,
                    error,
                }
            })
        };
        let day = Arc::new(opened(source.underlying, &QUOTES)?);
        let is_nifty = Some(source.underlying) == nifty;
        let other = nifty
            .filter(|_| !is_nifty)
            .and_then(|nifty| opened(nifty, &[]).ok());
        let vix = if is_nifty {
            Some(day.as_ref())
        } else {
            other.as_ref()
        };
        let row = market_row(&day, vix, sessions, rates);
        let minutes = minute_rows(&day, pricing);
        let (rows, held) = by_underlying.entry(source.underlying).or_default();
        rows.push(row);
        held.extend(minutes);
    }
    let mut written = MarketWritten::default();
    for (underlying, (rows, minutes)) in by_underlying {
        written.rows += rows.len() as u64;
        written.minute_rows += minutes.len() as u64;
        written
            .files
            .push(merge_into(&market_file(data, underlying), rows)?);
        if !minutes.is_empty() {
            merge_minutes(&minutes_file(data, underlying), minutes)?;
        }
    }
    Ok(written)
}

pub fn folder_of(path: &Path) -> Result<&Path, MarketError> {
    let no_folder = || {
        let error = std::io::Error::new(std::io::ErrorKind::InvalidInput, "no folder holds it");
        MarketError::Io(path.to_path_buf(), error)
    };
    path.parent().ok_or_else(no_folder)
}

pub fn merge_into(path: &Path, rows: Vec<MarketRow>) -> Result<PathBuf, MarketError> {
    let mut merged: BTreeMap<Date, MarketRow> = BTreeMap::new();
    if path.exists() {
        let table = |error| MarketError::Table(path.to_path_buf(), error);
        for row in read_table::<MarketRow>(path).map_err(table)? {
            merged.insert(row.date, row);
        }
    }
    for row in rows {
        merged.insert(row.date, row);
    }
    let folder = folder_of(path)?;
    fs::create_dir_all(folder).map_err(|error| MarketError::Io(folder.to_path_buf(), error))?;
    let partial = path.with_extension("parquet.partial");
    let rows: Vec<MarketRow> = merged.into_values().collect();
    write_table(&partial, &rows).map_err(|error| MarketError::Table(partial.clone(), error))?;
    fs::rename(&partial, path).map_err(|error| MarketError::Io(path.to_path_buf(), error))?;
    Ok(path.to_path_buf())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/registry/market.rs"]
mod tests;
