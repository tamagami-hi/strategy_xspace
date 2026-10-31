use crate::archive::chain::scan::{DayScan, SegmentScan, scan_day};
use crate::archive::error::{DayError, FileError};
use crate::archive::framing::TornTail;
use crate::archive::layout::{
    INDICES, Ignored, MatrixKind, Underlying, list_chain_days, list_matrix_days,
};
use crate::archive::matrix::report::{MatrixDayReport, matrix_day_report};
use crate::archive::matrix::scan::{MatrixDayScan, scan_matrix_day};
use crate::archive::segment;
use serde::Serialize;
use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::time::Duration;
use time::Date;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Filter {
    pub underlying: Option<Underlying>,
    pub from: Option<Date>,
    pub to: Option<Date>,
}

#[derive(Debug, thiserror::Error)]
pub enum CheckError {
    #[error("the archive has no folder INDICES/{0}")]
    NoUnderlyingFolder(String),
    #[error("the archive could not be listed: {0}")]
    Listing(#[from] io::Error),
}

#[derive(Debug, Serialize)]
pub struct Report {
    pub archive: String,
    pub version: &'static str,
    pub filter: FilterReport,
    pub days: Vec<DayReport>,
    pub matrix_days: Vec<MatrixDayReport>,
    pub ignored: Vec<IgnoredReport>,
    pub totals: Totals,
    #[serde(skip)]
    indices_found: bool,
}

#[derive(Debug, Serialize)]
pub struct FilterReport {
    pub underlying: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct DayReport {
    pub underlying: String,
    pub date: String,
    pub expiry_date: Option<String>,
    pub axis_untrusted: bool,
    pub schema_versions: Vec<u32>,
    pub kept_frames: u64,
    pub duplicates: u64,
    pub refused_frames: u64,
    pub first_timestamp_ms: Option<u64>,
    pub last_timestamp_ms: Option<u64>,
    pub raw_bytes: u64,
    pub decode_ms: f64,
    pub raw_mb_per_s: Option<f64>,
    pub error: Option<ErrorReport>,
    pub segments: Vec<SegmentReport>,
}

#[derive(Debug, Serialize)]
pub struct SegmentReport {
    pub file: String,
    pub segment: u32,
    pub schema_version: Option<u32>,
    pub trading_date: Option<String>,
    pub underlying: Option<String>,
    pub expiry_date: Option<String>,
    pub tickvault_rate: Option<f64>,
    pub compressed_bytes: u64,
    pub raw_bytes: u64,
    pub records: u64,
    pub data_frames: u64,
    pub first_timestamp_ms: Option<u64>,
    pub last_timestamp_ms: Option<u64>,
    pub torn_tail: Option<TornTail>,
    pub valid_frames: u64,
    pub refusals: BTreeMap<&'static str, u64>,
    pub sequence_resets: u64,
    pub decode_ms: f64,
    pub raw_mb_per_s: Option<f64>,
    pub error: Option<ErrorReport>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ErrorReport {
    pub kind: &'static str,
    pub detail: String,
}

#[derive(Debug, Serialize)]
pub struct IgnoredReport {
    pub path: String,
    pub reason: &'static str,
}

#[derive(Debug, Default, Serialize)]
pub struct Totals {
    pub files: u64,
    pub files_refused: u64,
    pub days: u64,
    pub days_refused: u64,
    pub records: u64,
    pub data_frames: u64,
    pub kept_frames: u64,
    pub duplicates: u64,
    pub refused_frames: u64,
    pub refusals: BTreeMap<&'static str, u64>,
    pub torn_tails: u64,
    pub axis_untrusted_days: BTreeMap<String, Vec<String>>,
    pub compressed_bytes: u64,
    pub raw_bytes: u64,
    pub decode_ms: f64,
    pub raw_mb_per_s: Option<f64>,
}

impl Report {
    pub fn indices_found(&self) -> bool {
        self.indices_found
    }

    pub fn complete(&self) -> bool {
        self.indices_found && self.totals.files_refused == 0 && self.totals.days_refused == 0
    }
}

pub fn decode_archive(root: &Path, filter: &Filter) -> Result<Report, CheckError> {
    let indices = root.join(INDICES);
    let mut report = Report {
        archive: root.display().to_string(),
        version: env!("CARGO_PKG_VERSION"),
        filter: FilterReport {
            underlying: filter
                .underlying
                .map(|underlying| underlying.name().to_string()),
            from: filter.from.map(|date| date.to_string()),
            to: filter.to.map(|date| date.to_string()),
        },
        days: Vec::new(),
        matrix_days: Vec::new(),
        ignored: Vec::new(),
        totals: Totals::default(),
        indices_found: indices.is_dir(),
    };
    let mut decode_time = Duration::ZERO;
    let mut ignored = Vec::new();
    if report.indices_found {
        if let Some(underlying) = filter.underlying
            && !indices.join(underlying.name()).is_dir()
        {
            return Err(CheckError::NoUnderlyingFolder(
                underlying.name().to_string(),
            ));
        }
        let listing = list_chain_days(root, filter.underlying)?;
        for files in listing.days.iter().filter(|day| within(day.date, filter)) {
            let scanned = scan_day(files);
            decode_time += scanned.decode_time();
            add_day(&mut report.totals, &scanned);
            report.days.push(day_report(&scanned));
        }
        ignored = listing.ignored;
    }
    let matrices = MatrixKind::ALL
        .into_iter()
        .filter(|_| filter.underlying.is_none());
    for kind in matrices.filter(|kind| root.join(kind.folder()).is_dir()) {
        let listing = list_matrix_days(root, kind)?;
        for files in listing.days.iter().filter(|day| within(day.date, filter)) {
            let scanned = scan_matrix_day(files);
            decode_time += scanned.decode_time();
            add_matrix_day(&mut report.totals, &scanned);
            report.matrix_days.push(matrix_day_report(&scanned));
        }
        ignored.extend(listing.ignored);
    }
    report.ignored = ignored.iter().map(ignored_report).collect();
    report.totals.decode_ms = millis(decode_time);
    report.totals.raw_mb_per_s = rate(report.totals.raw_bytes, decode_time);
    Ok(report)
}

fn within(date: Date, filter: &Filter) -> bool {
    filter.from.is_none_or(|from| date >= from) && filter.to.is_none_or(|to| date <= to)
}

fn add_day(totals: &mut Totals, day: &DayScan) {
    totals.days += 1;
    totals.days_refused += u64::from(day.error.is_some());
    totals.kept_frames += day.kept.len() as u64;
    totals.duplicates += day.duplicates;
    totals.refused_frames += day.refused_frames();
    if day.axis_untrusted() {
        let dates = totals
            .axis_untrusted_days
            .entry(day.underlying.name().to_string());
        dates.or_default().push(day.date.to_string());
    }
    add_segments(totals, &day.segments);
}

fn add_matrix_day(totals: &mut Totals, day: &MatrixDayScan) {
    totals.days += 1;
    totals.days_refused += u64::from(day.error.is_some());
    totals.kept_frames += day.kept.len() as u64;
    totals.duplicates += day.duplicates;
    totals.refused_frames += day.refused_frames();
    add_segments(totals, &day.segments);
}

fn add_segments<H>(totals: &mut Totals, segments: &[segment::SegmentScan<H>]) {
    for segment in segments {
        totals.files += 1;
        totals.files_refused += u64::from(segment.error.is_some());
        totals.records += segment.records;
        totals.data_frames += segment.data_frames;
        totals.torn_tails += u64::from(segment.torn_tail.is_some());
        totals.compressed_bytes += segment.compressed_bytes;
        totals.raw_bytes += segment.raw_bytes;
        for (kind, count) in &segment.refusals {
            *totals.refusals.entry(kind.name()).or_insert(0) += count;
        }
    }
}

fn day_report(day: &DayScan) -> DayReport {
    let decode_time = day.decode_time();
    DayReport {
        underlying: day.underlying.name().to_string(),
        date: day.date.to_string(),
        expiry_date: day.expiry_date().map(|date| date.to_string()),
        axis_untrusted: day.axis_untrusted(),
        schema_versions: day.schema_versions(),
        kept_frames: day.kept.len() as u64,
        duplicates: day.duplicates,
        refused_frames: day.refused_frames(),
        first_timestamp_ms: day.first_timestamp_ms(),
        last_timestamp_ms: day.last_timestamp_ms(),
        raw_bytes: day.raw_bytes(),
        decode_ms: millis(decode_time),
        raw_mb_per_s: rate(day.raw_bytes(), decode_time),
        error: day.error.as_ref().map(day_error_report),
        segments: day.segments.iter().map(segment_report).collect(),
    }
}

fn segment_report(segment: &SegmentScan) -> SegmentReport {
    let header = segment.header.as_ref();
    SegmentReport {
        file: segment.relative.clone(),
        segment: segment.segment,
        schema_version: segment.schema_version,
        trading_date: header.map(|h| h.trading_date.to_string()),
        underlying: header.map(|h| h.underlying.clone()),
        expiry_date: header.map(|h| h.expiry_date.to_string()),
        tickvault_rate: header.map(|h| h.tickvault_rate),
        compressed_bytes: segment.compressed_bytes,
        raw_bytes: segment.raw_bytes,
        records: segment.records,
        data_frames: segment.data_frames,
        first_timestamp_ms: segment.first_timestamp_ms,
        last_timestamp_ms: segment.last_timestamp_ms,
        torn_tail: segment.torn_tail,
        valid_frames: segment.valid_frames(),
        refusals: segment
            .refusals
            .iter()
            .map(|(kind, count)| (kind.name(), *count))
            .collect(),
        sequence_resets: segment.sequence_resets,
        decode_ms: millis(segment.decode_time),
        raw_mb_per_s: rate(segment.raw_bytes, segment.decode_time),
        error: segment.error.as_ref().map(file_error_report),
    }
}

pub(crate) fn file_error_report(error: &FileError) -> ErrorReport {
    ErrorReport {
        kind: error.kind(),
        detail: error.to_string(),
    }
}

pub(crate) fn day_error_report(error: &DayError) -> ErrorReport {
    ErrorReport {
        kind: error.kind(),
        detail: error.to_string(),
    }
}

fn ignored_report(ignored: &Ignored) -> IgnoredReport {
    IgnoredReport {
        path: ignored.relative.clone(),
        reason: ignored.reason.name(),
    }
}

pub(crate) fn millis(time: Duration) -> f64 {
    (time.as_secs_f64() * 1e6).round() / 1e3
}

pub(crate) fn rate(raw_bytes: u64, time: Duration) -> Option<f64> {
    let seconds = time.as_secs_f64();
    (seconds > 0.0).then(|| (raw_bytes as f64 / 1e6 / seconds * 10.0).round() / 10.0)
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/archive/check.rs"]
mod tests;
