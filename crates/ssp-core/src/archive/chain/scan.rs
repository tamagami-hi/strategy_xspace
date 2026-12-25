use crate::archive::chain::frame::validate_record;
use crate::archive::chain::header::{ChainHeader, SCHEMA_HEADER_AXIS, parse_header};
use crate::archive::error::{DayError, FileError, FrameRefusal};
use crate::archive::framing::{Framer, Step};
use crate::archive::layout::{ChainDayFiles, SegmentFile, Underlying};
use crate::archive::order::{FrameRef, Merged};
use crate::archive::segment::{self, Format, FrameEntry};
use crate::archive::source;
use std::collections::BTreeMap;
use std::io::{ErrorKind, Read};
use std::time::Duration;
use time::Date;

pub type SegmentScan = segment::SegmentScan<ChainHeader>;

pub(crate) struct ChainFormat {
    pub(crate) underlying: Underlying,
    pub(crate) date: Date,
}

impl Format for ChainFormat {
    type Header = ChainHeader;

    fn parse_header(&self, payload: &[u8]) -> Result<ChainHeader, FileError> {
        parse_header(payload)
    }

    fn check_header(&self, header: &ChainHeader) -> Result<(), FileError> {
        header.check_path(self.underlying, self.date)
    }

    fn validate(
        &self,
        offset: u64,
        payload: &[u8],
        header: &ChainHeader,
    ) -> Result<FrameEntry, FrameRefusal> {
        validate_record(offset, payload, header)
    }
}

pub fn scan_stream(scan: &mut SegmentScan, reader: impl Read, underlying: Underlying, date: Date) {
    scan_stream_with(scan, reader, underlying, date, &mut |_, _, _| {});
}

pub fn scan_stream_with(
    scan: &mut SegmentScan,
    reader: impl Read,
    underlying: Underlying,
    date: Date,
    visit: &mut impl FnMut(&FrameEntry, &[u8], &ChainHeader),
) {
    segment::scan_stream_with(scan, reader, &ChainFormat { underlying, date }, visit);
}

pub fn scan_segment(file: &SegmentFile, underlying: Underlying, date: Date) -> SegmentScan {
    scan_segment_with(file, underlying, date, &mut |_, _, _| {})
}

pub fn scan_segment_with(
    file: &SegmentFile,
    underlying: Underlying,
    date: Date,
    visit: &mut impl FnMut(&FrameEntry, &[u8], &ChainHeader),
) -> SegmentScan {
    segment::scan_segment_with(file, &ChainFormat { underlying, date }, visit)
}

pub fn scan_header(
    file: &SegmentFile,
    underlying: Underlying,
    date: Date,
) -> Result<ChainHeader, FileError> {
    let read = |error: std::io::Error| match error.raw_os_error() {
        Some(_) if error.kind() != ErrorKind::NotFound => FileError::Disk(error.to_string()),
        _ => FileError::Read(error.to_string()),
    };
    #[cfg(test)]
    source::opens::note_header(&file.path);
    let opened = source::open(&file.path).map_err(read)?;
    let mut framer = Framer::new(opened.reader);
    let header = match framer.next_step().map_err(read)? {
        Step::Record(record) => parse_header(record.payload)?,
        Step::Torn(_) | Step::End => return Err(FileError::NoHeader),
    };
    header.check_path(underlying, date)?;
    Ok(header)
}

#[derive(Debug, Clone)]
pub struct DayScan {
    pub underlying: Underlying,
    pub date: Date,
    pub segments: Vec<SegmentScan>,
    pub kept: Vec<FrameRef>,
    pub duplicates: u64,
    pub error: Option<DayError>,
}

impl DayScan {
    pub fn header(&self) -> Option<&ChainHeader> {
        match self.error {
            Some(_) => None,
            None => self.segments.first()?.header.as_ref(),
        }
    }

    pub fn expiry_date(&self) -> Option<Date> {
        self.header().map(|header| header.expiry_date)
    }

    pub fn axis_untrusted(&self) -> bool {
        self.segments
            .iter()
            .any(|segment| segment.schema_version == Some(SCHEMA_HEADER_AXIS))
    }

    pub fn schema_versions(&self) -> Vec<u32> {
        segment::schema_versions(&self.segments)
    }

    pub fn refusals(&self) -> BTreeMap<FrameRefusal, u64> {
        segment::refusals(&self.segments)
    }

    pub fn refused_frames(&self) -> u64 {
        self.segments.iter().map(SegmentScan::refused_frames).sum()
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

pub fn scan_day(files: &ChainDayFiles) -> DayScan {
    let segments = files
        .segments
        .iter()
        .map(|file| scan_segment(file, files.underlying, files.date))
        .collect();
    assemble_day(files.underlying, files.date, segments)
}

pub fn assemble_day(underlying: Underlying, date: Date, segments: Vec<SegmentScan>) -> DayScan {
    let error = day_error(&segments);
    let merged = match error {
        Some(_) => Merged::default(),
        None => segment::merge_segments(&segments),
    };
    DayScan {
        underlying,
        date,
        segments,
        kept: merged.kept,
        duplicates: merged.duplicates,
        error,
    }
}

fn day_error(segments: &[SegmentScan]) -> Option<DayError> {
    if let Some(refused) = segment::first_refused(segments) {
        return Some(refused);
    }
    let headers: Vec<(&str, &ChainHeader)> = segments
        .iter()
        .filter_map(|segment| Some((segment.relative.as_str(), segment.header.as_ref()?)))
        .collect();
    headers_disagree(&headers)
}

pub fn headers_disagree(headers: &[(&str, &ChainHeader)]) -> Option<DayError> {
    let identity = |header: &ChainHeader| {
        (
            header.trading_date,
            header.underlying.clone(),
            header.expiry_date,
        )
    };
    let first = identity(headers.first()?.1);
    if headers.iter().all(|(_, header)| identity(header) == first) {
        return None;
    }
    let named: Vec<String> = headers
        .iter()
        .map(|(relative, header)| {
            format!(
                "{relative} names {} {} expiring {}",
                header.underlying, header.trading_date, header.expiry_date
            )
        })
        .collect();
    Some(DayError::SegmentsDisagree(named.join("; ")))
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/chain/scan.rs"]
mod tests;
