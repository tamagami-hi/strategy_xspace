use crate::archive::check::{ErrorReport, day_error_report, file_error_report, millis, rate};
use crate::archive::framing::TornTail;
use crate::archive::matrix::scan::{MatrixDayScan, MatrixSegmentScan};
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
pub struct MatrixDayReport {
    pub source: &'static str,
    pub date: String,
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
    pub segments: Vec<MatrixSegmentReport>,
}

#[derive(Debug, Serialize)]
pub struct MatrixSegmentReport {
    pub file: String,
    pub segment: u32,
    pub schema_version: Option<u32>,
    pub trading_date: Option<String>,
    pub rows: Option<usize>,
    pub futures: Option<usize>,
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

pub fn matrix_day_report(day: &MatrixDayScan) -> MatrixDayReport {
    let decode_time = day.decode_time();
    MatrixDayReport {
        source: day.kind.folder(),
        date: day.date.to_string(),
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

fn segment_report(segment: &MatrixSegmentScan) -> MatrixSegmentReport {
    let header = segment.header.as_ref();
    MatrixSegmentReport {
        file: segment.relative.clone(),
        segment: segment.segment,
        schema_version: segment.schema_version,
        trading_date: header.map(|h| h.trading_date.to_string()),
        rows: header.map(|h| h.rows.len()),
        futures: header.map(|h| h.rows.iter().map(|row| row.futures.len()).sum()),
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

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/matrix/report.rs"]
mod tests;
