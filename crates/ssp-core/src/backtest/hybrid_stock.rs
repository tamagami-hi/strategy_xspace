use super::candle_stock::{stock_run_days, stock_survey};
use super::hybrid_days::{Prefer, Sides, Split, candidates, split};
use super::input::{LeftOut, RunError, RunInput};
use super::session::RunDays;
use crate::archive::layout::{MatrixKind, list_chain_days, list_matrix_days};
use crate::candles::stock_source::StockSource;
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
    let survey = stock_survey(source, (&mut walked, input.registry), stop)?;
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
    let held = listed(archive, Some(MatrixKind::Stocks))?;
    let mut archived_dates = held.clone();
    archived_dates.extend(listed(archive, Some(MatrixKind::IndexFno))?);
    archived_dates.extend(listed(archive, None)?);
    let dates: BTreeSet<Date> = archived_dates.range(from..=to).copied().collect();
    let left_out = dates
        .iter()
        .filter(|date| !held.contains(date))
        .map(|date| {
            let detail = "STOCKS has no file for the day".to_string();
            (*date, LeftOut::new(*date, DayStatus::NoData, detail))
        })
        .collect();
    let days = RunDays {
        archived_dates,
        dates,
        days: BTreeMap::new(),
        left_out,
    };
    Ok((days, held))
}

fn listed(archive: &Path, kind: Option<MatrixKind>) -> Result<BTreeSet<Date>, RunError> {
    let read = match kind {
        Some(kind) => list_matrix_days(archive, kind).map(|listing| {
            let days = listing.days.into_iter();
            days.map(|day| day.date).collect()
        }),
        None => list_chain_days(archive, None).map(|listing| {
            let days = listing.days.into_iter();
            days.map(|day| day.date).collect()
        }),
    };
    match read {
        Ok(dates) => Ok(dates),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(BTreeSet::new()),
        Err(error) => Err(RunError::Archive(error.to_string())),
    }
}
