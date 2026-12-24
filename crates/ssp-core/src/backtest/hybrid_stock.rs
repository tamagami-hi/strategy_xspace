use super::candle_stock::{stock_run_days, stock_survey};
use super::hybrid_days::{Prefer, Sides, Split, candidates, split};
use super::input::{LeftOut, RunError, RunInput};
use super::session::RunDays;
use crate::archive::error::{DayError, FileError};
use crate::archive::layout::{MatrixDayFiles, MatrixKind, list_chain_days, list_matrix_days};
use crate::archive::matrix::scan::scan_matrix_header;
use crate::candles::stock_source::StockSource;
use crate::clock::ClockError;
use crate::results::daily::DayStatus;
use crate::spec::document::Document;
use std::collections::{BTreeMap, BTreeSet};
use std::io::ErrorKind;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use time::Date;

pub(super) fn stock_hybrid_days(
    input: &RunInput<'_>,
    (document, symbol, prefer): (&Document, &str, Prefer),
    (source, root): (&StockSource, &Path),
    stop: &AtomicBool,
) -> Result<Split, RunError> {
    let range = (input.fields.date_from, input.fields.date_to);
    let (seconds, held) = stock_seconds(input.archive, range)?;
    let candles = stock_run_days(root, (document, symbol), range)?;
    let per_second: BTreeSet<Date> = seconds.run_dates().into_iter().collect();
    let mut walked = candidates(prefer, &per_second, &candles);
    let survey = stock_survey(source, &mut walked, stop)?;
    let sides = Sides {
        seconds,
        held,
        candles,
    };
    Ok(split(prefer, sides, walked, survey))
}

fn stock_seconds(
    archive: &Path,
    (from, to): (Date, Date),
) -> Result<(RunDays, BTreeSet<Date>), RunError> {
    let of_kind = |kind| found(list_matrix_days(archive, kind));
    let stocks = of_kind(MatrixKind::Stocks)?.map_or_else(Vec::new, |listing| listing.days);
    let indices = of_kind(MatrixKind::IndexFno)?.map_or_else(Vec::new, |listing| listing.days);
    let chains = found(list_chain_days(archive, None))?.map_or_else(Vec::new, |found| found.days);
    let held: BTreeSet<Date> = stocks.iter().map(|day| day.date).collect();
    let others = indices.iter().map(|day| day.date);
    let others = others.chain(chains.iter().map(|day| day.date));
    let archived_dates: BTreeSet<Date> = held.iter().copied().chain(others).collect();
    let dates: BTreeSet<Date> = archived_dates.range(from..=to).copied().collect();
    let absent = dates
        .iter()
        .filter(|date| !held.contains(date))
        .map(|date| {
            let detail = "STOCKS has no file for the day".to_string();
            (*date, LeftOut::new(*date, DayStatus::NoData, detail))
        });
    let mut left_out: BTreeMap<Date, LeftOut> = absent.collect();
    for day in stocks.iter().filter(|day| dates.contains(&day.date)) {
        if let Some(error) = refused(day) {
            let out = LeftOut::of_failed_open(day.date, ClockError::Day(error))?;
            left_out.insert(day.date, out);
        }
    }
    let days = RunDays {
        archived_dates,
        dates,
        days: BTreeMap::new(),
        left_out,
    };
    Ok((days, held))
}

fn refused(day: &MatrixDayFiles) -> Option<DayError> {
    day.segments.iter().find_map(|segment| {
        let error = scan_matrix_header(segment, day.kind, day.date).err()?;
        let file = segment.relative.clone();
        (!matches!(error, FileError::Read(_))).then_some(DayError::FileRefused { file, error })
    })
}

pub(super) fn listed(archive: &Path, kind: Option<MatrixKind>) -> Result<BTreeSet<Date>, RunError> {
    let dates: Option<BTreeSet<Date>> = match kind {
        Some(kind) => found(list_matrix_days(archive, kind))?
            .map(|listing| listing.days.into_iter().map(|day| day.date).collect()),
        None => found(list_chain_days(archive, None))?
            .map(|listing| listing.days.into_iter().map(|day| day.date).collect()),
    };
    Ok(dates.unwrap_or_default())
}

fn found<T>(read: std::io::Result<T>) -> Result<Option<T>, RunError> {
    match read {
        Ok(listing) => Ok(Some(listing)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(RunError::Archive(error.to_string())),
    }
}
