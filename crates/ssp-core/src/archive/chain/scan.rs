use crate::archive::chain::frame::{FrameEntry, validate_record};
use crate::archive::chain::header::{
    ChainHeader, SCHEMA_HEADER_AXIS, TAG_DATA, parse_header, schema_version,
};
use crate::archive::error::{DayError, FileError, FrameRefusal};
use crate::archive::framing::{Framer, Record, Step, TornTail};
use crate::archive::layout::{ChainDayFiles, SegmentFile, Underlying};
use crate::archive::order::{FrameRef, Merged, merge};
use crate::archive::source;
use crate::archive::wire::array;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::time::{Duration, Instant};
use time::Date;

const TAG_AND_TIMESTAMP: usize = 12;

#[derive(Debug, Clone)]
pub struct SegmentScan {
    pub relative: String,
    pub segment: u32,
    pub schema_version: Option<u32>,
    pub header: Option<ChainHeader>,
    pub compressed_bytes: u64,
    pub raw_bytes: u64,
    pub records: u64,
    pub data_frames: u64,
    pub first_timestamp_ms: Option<u64>,
    pub last_timestamp_ms: Option<u64>,
    pub torn_tail: Option<TornTail>,
    pub entries: Vec<FrameEntry>,
    pub refusals: BTreeMap<FrameRefusal, u64>,
    pub sequence_resets: u64,
    pub decode_time: Duration,
    pub error: Option<FileError>,
}

impl SegmentScan {
    pub fn empty(file: &SegmentFile) -> Self {
        Self {
            relative: file.relative.clone(),
            segment: file.segment,
            schema_version: None,
            header: None,
            compressed_bytes: 0,
            raw_bytes: 0,
            records: 0,
            data_frames: 0,
            first_timestamp_ms: None,
            last_timestamp_ms: None,
            torn_tail: None,
            entries: Vec::new(),
            refusals: BTreeMap::new(),
            sequence_resets: 0,
            decode_time: Duration::ZERO,
            error: None,
        }
    }

    pub fn valid_frames(&self) -> u64 {
        self.entries.len() as u64
    }

    pub fn refused_frames(&self) -> u64 {
        self.refusals.values().sum()
    }

    fn take(
        &mut self,
        record: Record<'_>,
        underlying: Underlying,
        date: Date,
        visit: &mut impl FnMut(&FrameEntry, &[u8], &ChainHeader),
    ) {
        self.records += 1;
        self.count_as_tickvault_does(record.payload);
        if self.records == 1 {
            self.schema_version = schema_version(record.payload);
            match parse_header(record.payload) {
                Ok(header) => {
                    self.error = header.check_path(underlying, date).err();
                    self.header = Some(header);
                }
                Err(error) => self.error = Some(error),
            }
            return;
        }
        let Some(header) = self.header.as_ref().filter(|_| self.error.is_none()) else {
            return;
        };
        match validate_record(record.offset, record.payload, header) {
            Ok(entry) => {
                if self
                    .entries
                    .last()
                    .is_some_and(|last| entry.sequence <= last.sequence)
                {
                    self.sequence_resets += 1;
                }
                self.entries.push(entry);
                visit(&entry, record.payload, header);
            }
            Err(refusal) => *self.refusals.entry(refusal).or_insert(0) += 1,
        }
    }

    fn count_as_tickvault_does(&mut self, payload: &[u8]) {
        if payload.len() < TAG_AND_TIMESTAMP || u32::from_le_bytes(array(&payload[..4])) != TAG_DATA
        {
            return;
        }
        let timestamp_ms = u64::from_le_bytes(array(&payload[4..TAG_AND_TIMESTAMP]));
        self.data_frames += 1;
        self.first_timestamp_ms.get_or_insert(timestamp_ms);
        self.last_timestamp_ms = Some(timestamp_ms);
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
    let mut framer = Framer::new(reader);
    loop {
        match framer.next_step() {
            Ok(Step::Record(record)) => scan.take(record, underlying, date, visit),
            Ok(Step::Torn(tail)) => {
                scan.torn_tail = Some(tail);
                break;
            }
            Ok(Step::End) => break,
            Err(error) => {
                scan.error = Some(FileError::Read(error.to_string()));
                break;
            }
        }
    }
    scan.raw_bytes = framer.consumed();
    if scan.records == 0 && scan.error.is_none() {
        scan.error = Some(FileError::NoHeader);
    }
    if scan.error.is_some() {
        scan.entries.clear();
        scan.sequence_resets = 0;
    }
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
    let started = Instant::now();
    let mut scan = SegmentScan::empty(file);
    match source::open(&file.path) {
        Ok(opened) => {
            scan.compressed_bytes = opened.compressed_bytes;
            scan_stream_with(&mut scan, opened.reader, underlying, date, visit);
        }
        Err(error) => scan.error = Some(FileError::Read(error.to_string())),
    }
    scan.decode_time = started.elapsed();
    scan
}

pub fn scan_header(
    file: &SegmentFile,
    underlying: Underlying,
    date: Date,
) -> Result<ChainHeader, FileError> {
    let read = |error: std::io::Error| FileError::Read(error.to_string());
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
        let versions: BTreeSet<u32> = self
            .segments
            .iter()
            .filter_map(|s| s.schema_version)
            .collect();
        versions.into_iter().collect()
    }

    pub fn refusals(&self) -> BTreeMap<FrameRefusal, u64> {
        let mut total = BTreeMap::new();
        for (kind, count) in self.segments.iter().flat_map(|s| &s.refusals) {
            *total.entry(*kind).or_insert(0) += count;
        }
        total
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
        None => merge(frame_refs(&segments)),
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

fn frame_refs(segments: &[SegmentScan]) -> Vec<FrameRef> {
    let mut frames = Vec::new();
    for (segment, scan) in segments.iter().enumerate() {
        for (entry, found) in scan.entries.iter().enumerate() {
            frames.push(FrameRef {
                segment,
                entry,
                timestamp_ms: found.timestamp_ms,
                sequence: found.sequence,
            });
        }
    }
    frames
}

fn day_error(segments: &[SegmentScan]) -> Option<DayError> {
    for segment in segments {
        if let Some(error) = &segment.error {
            return Some(DayError::FileRefused {
                file: segment.relative.clone(),
                error: error.clone(),
            });
        }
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
