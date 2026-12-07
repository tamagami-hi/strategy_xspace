use crate::archive::chain::frame::ChainFrame;
use crate::archive::chain::header::ChainHeader;
use crate::archive::chain::scan::{
    DayScan, SegmentScan, assemble_day, scan_segment_with, scan_stream_with,
};
use crate::archive::layout::{ChainDayFiles, SegmentFile, Underlying};
use crate::archive::segment::FrameEntry;
use std::io::Read;
use time::Date;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SegmentAxes {
    distinct: Vec<Vec<i64>>,
    of_entry: Vec<u32>,
}

impl SegmentAxes {
    pub fn distinct(&self) -> usize {
        self.distinct.len()
    }

    pub(crate) fn axis(&self, entry: usize) -> &[i64] {
        &self.distinct[self.of_entry[entry] as usize]
    }

    fn record(&mut self, entry: &FrameEntry, payload: &[u8], header: &ChainHeader) {
        let frame = ChainFrame::validated(payload, header, entry.width);
        let repeated = self
            .distinct
            .last()
            .is_some_and(|last| last.iter().copied().eq(frame.strikes()));
        if !repeated {
            self.distinct.push(frame.strikes().collect());
        }
        self.of_entry.push((self.distinct.len() - 1) as u32);
    }

    fn settle(&mut self, scan: &SegmentScan) {
        if scan.error.is_some() {
            *self = Self::default();
        }
    }
}

pub fn scan_stream_axes(
    scan: &mut SegmentScan,
    reader: impl Read,
    underlying: Underlying,
    date: Date,
) -> SegmentAxes {
    let mut axes = SegmentAxes::default();
    scan_stream_with(
        scan,
        reader,
        underlying,
        date,
        &mut |entry, payload, header| axes.record(entry, payload, header),
    );
    axes.settle(scan);
    axes
}

pub fn scan_segment_axes(
    file: &SegmentFile,
    underlying: Underlying,
    date: Date,
) -> (SegmentScan, SegmentAxes) {
    scan_segment_axes_with(file, underlying, date, &mut |_, _, _| {})
}

pub fn scan_segment_axes_with(
    file: &SegmentFile,
    underlying: Underlying,
    date: Date,
    also: &mut impl FnMut(&FrameEntry, &[u8], &ChainHeader),
) -> (SegmentScan, SegmentAxes) {
    let mut axes = SegmentAxes::default();
    let scan = scan_segment_with(file, underlying, date, &mut |entry, payload, header| {
        axes.record(entry, payload, header);
        also(entry, payload, header);
    });
    axes.settle(&scan);
    (scan, axes)
}

#[derive(Debug, Clone)]
pub struct DayAxes {
    scan: DayScan,
    segments: Vec<SegmentAxes>,
}

impl DayAxes {
    pub(crate) fn of(scan: DayScan, segments: Vec<SegmentAxes>) -> Self {
        Self { scan, segments }
    }

    pub fn scan(&self) -> &DayScan {
        &self.scan
    }

    pub fn kept_axes(&self) -> impl Iterator<Item = &[i64]> + '_ {
        self.scan
            .kept
            .iter()
            .map(|kept| self.segments[kept.segment].axis(kept.entry))
    }

    pub fn distinct_axes(&self) -> usize {
        self.segments.iter().map(SegmentAxes::distinct).sum()
    }
}

pub fn scan_day_axes(files: &ChainDayFiles) -> DayAxes {
    let (scans, segments) = files
        .segments
        .iter()
        .map(|file| scan_segment_axes(file, files.underlying, files.date))
        .unzip();
    DayAxes {
        scan: assemble_day(files.underlying, files.date, scans),
        segments,
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/chain/axes.rs"]
mod tests;
