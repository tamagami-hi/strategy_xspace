use crate::archive::error::{DayError, FileError, FrameRefusal};
use crate::archive::framing::{Framer, Step};
use crate::archive::layout::{MatrixDayFiles, MatrixKind, SegmentFile};
use crate::archive::matrix::frame::validate_record;
use crate::archive::matrix::header::{MatrixHeader, parse_header};
use crate::archive::order::{FrameRef, Merged};
use crate::archive::segment::{self, Format, FrameEntry};
use crate::archive::source;
use std::collections::BTreeMap;
use std::io::{ErrorKind, Read};
use std::time::Duration;
use time::Date;

pub type MatrixSegmentScan = segment::SegmentScan<MatrixHeader>;

pub(crate) struct MatrixFormat {
    pub(crate) kind: MatrixKind,
    pub(crate) date: Date,
}

impl Format for MatrixFormat {
    type Header = MatrixHeader;

    fn parse_header(&self, payload: &[u8]) -> Result<MatrixHeader, FileError> {
        parse_header(self.kind, payload)
    }

    fn check_header(&self, header: &MatrixHeader) -> Result<(), FileError> {
        header.check_path(self.date)
    }

    fn validate(
        &self,
        offset: u64,
        payload: &[u8],
        header: &MatrixHeader,
    ) -> Result<FrameEntry, FrameRefusal> {
        validate_record(offset, payload, header)
    }
}

pub fn scan_matrix_stream(
    scan: &mut MatrixSegmentScan,
    reader: impl Read,
    kind: MatrixKind,
    date: Date,
    visit: &mut impl FnMut(&FrameEntry, &[u8], &MatrixHeader),
) {
    segment::scan_stream_with(scan, reader, &MatrixFormat { kind, date }, visit);
}

pub fn scan_matrix_header(
    file: &SegmentFile,
    kind: MatrixKind,
    date: Date,
) -> Result<MatrixHeader, FileError> {
    let read = |error: std::io::Error| match error.kind() {
        ErrorKind::UnexpectedEof => FileError::CutOff(error.to_string()),
        _ => FileError::Read(error.to_string()),
    };
    #[cfg(test)]
    source::opens::note_header(&file.path);
    let opened = source::open(&file.path).map_err(read)?;
    let mut framer = Framer::new(opened.reader);
    let header = match framer.next_step().map_err(read)? {
        Step::Record(record) => parse_header(kind, record.payload)?,
        Step::Torn(_) | Step::End => return Err(FileError::NoHeader),
    };
    header.check_path(date)?;
    Ok(header)
}

pub fn scan_matrix_segment(file: &SegmentFile, kind: MatrixKind, date: Date) -> MatrixSegmentScan {
    scan_matrix_segment_with(file, kind, date, &mut |_, _, _| {})
}

pub fn scan_matrix_segment_with(
    file: &SegmentFile,
    kind: MatrixKind,
    date: Date,
    visit: &mut impl FnMut(&FrameEntry, &[u8], &MatrixHeader),
) -> MatrixSegmentScan {
    segment::scan_segment_with(file, &MatrixFormat { kind, date }, visit)
}

#[derive(Debug, Clone)]
pub struct MatrixDayScan {
    pub kind: MatrixKind,
    pub date: Date,
    pub segments: Vec<MatrixSegmentScan>,
    pub kept: Vec<FrameRef>,
    pub duplicates: u64,
    pub error: Option<DayError>,
}

impl MatrixDayScan {
    pub fn schema_versions(&self) -> Vec<u32> {
        segment::schema_versions(&self.segments)
    }

    pub fn refusals(&self) -> BTreeMap<FrameRefusal, u64> {
        segment::refusals(&self.segments)
    }

    pub fn refused_frames(&self) -> u64 {
        self.segments
            .iter()
            .map(MatrixSegmentScan::refused_frames)
            .sum()
    }

    pub fn first_timestamp_ms(&self) -> Option<u64> {
        self.kept.first().map(|frame| frame.timestamp_ms)
    }

    pub fn last_timestamp_ms(&self) -> Option<u64> {
        self.kept.last().map(|frame| frame.timestamp_ms)
    }

    pub fn raw_bytes(&self) -> u64 {
        self.segments.iter().map(|s| s.raw_bytes).sum()
    }

    pub fn decode_time(&self) -> Duration {
        self.segments.iter().map(|s| s.decode_time).sum()
    }
}

pub fn scan_matrix_day(files: &MatrixDayFiles) -> MatrixDayScan {
    let segments: Vec<MatrixSegmentScan> = files
        .segments
        .iter()
        .map(|file| scan_matrix_segment(file, files.kind, files.date))
        .collect();
    day_scan_of(files, segments)
}

pub fn day_scan_of(files: &MatrixDayFiles, segments: Vec<MatrixSegmentScan>) -> MatrixDayScan {
    let error = segment::first_refused(&segments);
    let merged = match error {
        Some(_) => Merged::default(),
        None => segment::merge_segments(&segments),
    };
    MatrixDayScan {
        kind: files.kind,
        date: files.date,
        segments,
        kept: merged.kept,
        duplicates: merged.duplicates,
        error,
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/matrix/scan.rs"]
mod tests;
