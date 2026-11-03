use crate::archive::chain::header::{TAG_DATA, schema_version};
use crate::archive::error::{DayError, FileError, FrameRefusal};
use crate::archive::framing::{Framer, Record, Step, TornTail};
use crate::archive::layout::SegmentFile;
use crate::archive::order::{FrameRef, Merged, merge};
use crate::archive::source;
use crate::archive::wire::array;
use aws_lc_rs::digest::{Context, SHA256};
use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Read};
use std::time::{Duration, Instant};

const TAG_AND_TIMESTAMP: usize = 12;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameEntry {
    pub offset: u64,
    pub length: usize,
    pub timestamp_ms: u64,
    pub sequence: u64,
    pub width: usize,
}

pub trait Format {
    type Header;

    fn parse_header(&self, payload: &[u8]) -> Result<Self::Header, FileError>;

    fn check_header(&self, header: &Self::Header) -> Result<(), FileError>;

    fn validate(
        &self,
        offset: u64,
        payload: &[u8],
        header: &Self::Header,
    ) -> Result<FrameEntry, FrameRefusal>;
}

#[derive(Debug, Clone)]
pub struct SegmentScan<H> {
    pub relative: String,
    pub segment: u32,
    pub schema_version: Option<u32>,
    pub header: Option<H>,
    pub compressed_bytes: u64,
    pub raw_bytes: u64,
    pub fingerprint: [u8; 32],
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

impl<H> SegmentScan<H> {
    pub fn empty(file: &SegmentFile) -> Self {
        Self {
            relative: file.relative.clone(),
            segment: file.segment,
            schema_version: None,
            header: None,
            compressed_bytes: 0,
            raw_bytes: 0,
            fingerprint: [0; 32],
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

    fn take<F: Format<Header = H>>(
        &mut self,
        record: Record<'_>,
        format: &F,
        visit: &mut impl FnMut(&FrameEntry, &[u8], &H),
    ) {
        self.records += 1;
        self.count_as_tickvault_does(record.payload);
        if self.records == 1 {
            self.schema_version = schema_version(record.payload);
            match format.parse_header(record.payload) {
                Ok(header) => {
                    self.error = format.check_header(&header).err();
                    self.header = Some(header);
                }
                Err(error) => self.error = Some(error),
            }
            return;
        }
        let Some(header) = self.header.as_ref().filter(|_| self.error.is_none()) else {
            return;
        };
        match format.validate(record.offset, record.payload, header) {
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

struct Fingerprinted<'a, R> {
    reader: R,
    digest: &'a mut Context,
}

impl<R: Read> Read for Fingerprinted<'_, R> {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        let read = self.reader.read(buffer)?;
        self.digest.update(&buffer[..read]);
        Ok(read)
    }
}

pub fn scan_stream_with<F: Format>(
    scan: &mut SegmentScan<F::Header>,
    reader: impl Read,
    format: &F,
    visit: &mut impl FnMut(&FrameEntry, &[u8], &F::Header),
) {
    let mut digest = Context::new(&SHA256);
    let mut framer = Framer::new(Fingerprinted {
        reader,
        digest: &mut digest,
    });
    loop {
        match framer.next_step() {
            Ok(Step::Record(record)) => scan.take(record, format, visit),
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
    drop(framer);
    scan.fingerprint = array(digest.finish().as_ref());
    if scan.records == 0 && scan.error.is_none() {
        scan.error = Some(FileError::NoHeader);
    }
    if scan.error.is_some() {
        scan.entries.clear();
        scan.sequence_resets = 0;
    }
}

pub fn scan_segment_with<F: Format>(
    file: &SegmentFile,
    format: &F,
    visit: &mut impl FnMut(&FrameEntry, &[u8], &F::Header),
) -> SegmentScan<F::Header> {
    let started = Instant::now();
    let mut scan = SegmentScan::empty(file);
    match source::open(&file.path) {
        Ok(opened) => {
            scan.compressed_bytes = opened.compressed_bytes;
            scan_stream_with(&mut scan, opened.reader, format, visit);
        }
        Err(error) => scan.error = Some(FileError::Read(error.to_string())),
    }
    scan.decode_time = started.elapsed();
    scan
}

pub fn merge_segments<H>(segments: &[SegmentScan<H>]) -> Merged {
    let mut frames = Vec::new();
    for (segment, scan) in segments.iter().enumerate() {
        for (entry, found) in scan.entries.iter().enumerate() {
            frames.push(FrameRef {
                segment,
                entry,
                timestamp_ms: found.timestamp_ms,
            });
        }
    }
    merge(frames)
}

pub fn first_refused<H>(segments: &[SegmentScan<H>]) -> Option<DayError> {
    segments.iter().find_map(|segment| {
        let error = segment.error.as_ref()?;
        Some(DayError::FileRefused {
            file: segment.relative.clone(),
            error: error.clone(),
        })
    })
}

pub fn refusals<H>(segments: &[SegmentScan<H>]) -> BTreeMap<FrameRefusal, u64> {
    let mut total = BTreeMap::new();
    for (kind, count) in segments.iter().flat_map(|s| &s.refusals) {
        *total.entry(*kind).or_insert(0) += count;
    }
    total
}

pub fn schema_versions<H>(segments: &[SegmentScan<H>]) -> Vec<u32> {
    let versions: BTreeSet<u32> = segments.iter().filter_map(|s| s.schema_version).collect();
    versions.into_iter().collect()
}
