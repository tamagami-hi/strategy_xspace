use crate::archive::chain::header::{ChainHeader, SCHEMA_HEADER_AXIS};
use crate::archive::chain::scan::{headers_disagree, scan_header};
use crate::archive::error::DayError;
use crate::archive::layout::{ChainDayFiles, list_chain_days};
use crate::results::daily::DayStatus;
use std::collections::BTreeSet;
use std::io;
use std::path::Path;
use time::Date;

pub const UNTRUSTED_AXIS: &str = "a schema-1 day's strike axis is untrusted (row 28)";

#[derive(Debug, Clone)]
pub struct IndexDay {
    pub files: ChainDayFiles,
    headers: Result<Vec<ChainHeader>, DayError>,
}

impl IndexDay {
    pub fn read(files: ChainDayFiles) -> Self {
        let headers = read_headers(&files);
        Self { files, headers }
    }

    pub fn error(&self) -> Option<&DayError> {
        self.headers.as_ref().err()
    }

    pub fn expiry_date(&self) -> Option<Date> {
        let headers = self.headers.as_ref().ok()?;
        headers.first().map(|header| header.expiry_date)
    }

    pub fn left_out(&self, allow_untrusted: bool) -> Option<(DayStatus, String)> {
        if let Some(error) = self.error() {
            return Some((DayStatus::NoData, error.to_string()));
        }
        (self.axis_untrusted() && !allow_untrusted)
            .then(|| (DayStatus::AxisUntrusted, UNTRUSTED_AXIS.to_string()))
    }

    pub fn axis_untrusted(&self) -> bool {
        match &self.headers {
            Ok(headers) => headers
                .iter()
                .any(|header| header.schema_version == SCHEMA_HEADER_AXIS),
            Err(_) => true,
        }
    }

    pub fn dte(&self) -> Option<i64> {
        self.expiry_date()
            .map(|expiry| dte(expiry, self.files.date))
    }
}

fn read_headers(files: &ChainDayFiles) -> Result<Vec<ChainHeader>, DayError> {
    let mut headers = Vec::with_capacity(files.segments.len());
    for segment in &files.segments {
        let header = scan_header(segment, files.underlying, files.date).map_err(|error| {
            DayError::FileRefused {
                file: segment.relative.clone(),
                error,
            }
        })?;
        headers.push(header);
    }
    let named: Vec<(&str, &ChainHeader)> = files
        .segments
        .iter()
        .map(|segment| segment.relative.as_str())
        .zip(&headers)
        .collect();
    match headers_disagree(&named) {
        Some(error) => Err(error),
        None => Ok(headers),
    }
}

pub fn index_days(root: &Path) -> io::Result<Vec<IndexDay>> {
    let listing = list_chain_days(root, None)?;
    Ok(listing.days.into_iter().map(IndexDay::read).collect())
}

pub fn index_days_within(root: &Path, from: Date, to: Date) -> io::Result<Vec<IndexDay>> {
    let listing = list_chain_days(root, None)?;
    let in_range = |files: &ChainDayFiles| files.date >= from && files.date <= to;
    let held: BTreeSet<_> = listing
        .days
        .iter()
        .filter(|files| in_range(files))
        .map(|files| files.underlying)
        .collect();
    let mut kept = BTreeSet::new();
    let read = listing.days.into_iter().filter(|files| {
        in_range(files) || (!held.contains(&files.underlying) && kept.insert(files.underlying))
    });
    Ok(read.map(IndexDay::read).collect())
}

pub fn trading_dates(days: &[IndexDay]) -> Vec<Date> {
    let dates: BTreeSet<Date> = days.iter().map(|day| day.files.date).collect();
    dates.into_iter().collect()
}

pub fn dte(expiry: Date, date: Date) -> i64 {
    (expiry - date).whole_days()
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/calendar/days.rs"]
mod tests;
