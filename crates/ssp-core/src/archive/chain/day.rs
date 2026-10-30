use crate::archive::chain::frame::ChainFrame;
use crate::archive::chain::header::ChainHeader;
use crate::archive::chain::scan::{DayScan, SegmentScan, assemble_day, scan_stream};
use crate::archive::error::{DayError, FileError};
use crate::archive::framing::LENGTH_PREFIX;
use crate::archive::layout::{Underlying, chain_day_files};
use crate::archive::order::FrameRef;
use crate::archive::source;
use std::path::Path;
use std::time::Instant;
use time::Date;

pub struct ChainDay {
    scan: DayScan,
    bytes: Vec<Vec<u8>>,
}

impl ChainDay {
    pub fn open(root: &Path, underlying: Underlying, date: Date) -> Result<Self, DayError> {
        let files = chain_day_files(root, underlying, date)
            .map_err(|error| DayError::Listing(error.to_string()))?
            .ok_or_else(|| DayError::Missing {
                underlying: underlying.name().to_string(),
                date,
            })?;
        let mut segments = Vec::with_capacity(files.segments.len());
        let mut bytes = Vec::with_capacity(files.segments.len());
        for file in &files.segments {
            let started = Instant::now();
            let mut scan = SegmentScan::empty(file);
            let raw = source::open(&file.path).and_then(|opened| {
                scan.compressed_bytes = opened.compressed_bytes;
                opened.read_all()
            });
            match raw {
                Ok(raw) => {
                    scan_stream(&mut scan, raw.as_slice(), underlying, date);
                    bytes.push(raw);
                }
                Err(error) => {
                    scan.error = Some(FileError::Read(error.to_string()));
                    bytes.push(Vec::new());
                }
            }
            scan.decode_time = started.elapsed();
            segments.push(scan);
        }
        let scan = assemble_day(underlying, date, segments);
        match scan.error.clone() {
            Some(error) => Err(error),
            None => Ok(Self { scan, bytes }),
        }
    }

    pub fn scan(&self) -> &DayScan {
        &self.scan
    }

    pub fn underlying(&self) -> Underlying {
        self.scan.underlying
    }

    pub fn date(&self) -> Date {
        self.scan.date
    }

    pub fn expiry_date(&self) -> Date {
        self.header(0).expiry_date
    }

    pub fn axis_untrusted(&self) -> bool {
        self.scan.axis_untrusted()
    }

    pub fn duplicates(&self) -> u64 {
        self.scan.duplicates
    }

    pub fn refused_frames(&self) -> u64 {
        self.scan.refused_frames()
    }

    pub fn len(&self) -> usize {
        self.scan.kept.len()
    }

    pub fn is_empty(&self) -> bool {
        self.scan.kept.is_empty()
    }

    pub fn frame(&self, index: usize) -> ChainFrame<'_> {
        let kept = self.scan.kept[index];
        let entry = self.scan.segments[kept.segment].entries[kept.entry];
        let start = entry.offset as usize + LENGTH_PREFIX;
        let payload = &self.bytes[kept.segment][start..start + entry.length];
        ChainFrame::validated(payload, self.header(kept.segment), entry.width)
    }

    pub fn frames(&self) -> impl Iterator<Item = ChainFrame<'_>> + '_ {
        (0..self.len()).map(|index| self.frame(index))
    }

    pub fn at_second(&self, second: u64) -> Option<ChainFrame<'_>> {
        let index = self
            .scan
            .kept
            .binary_search_by_key(&second, FrameRef::second)
            .ok()?;
        Some(self.frame(index))
    }

    pub fn at_or_before(&self, second: u64) -> Option<ChainFrame<'_>> {
        let after = self
            .scan
            .kept
            .partition_point(|frame| frame.second() <= second);
        Some(self.frame(after.checked_sub(1)?))
    }

    fn header(&self, segment: usize) -> &ChainHeader {
        self.scan.segments[segment]
            .header
            .as_ref()
            .expect("an opened day has every segment's header")
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/chain/day.rs"]
mod tests;
