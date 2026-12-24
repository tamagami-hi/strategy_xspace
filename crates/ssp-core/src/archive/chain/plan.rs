use crate::archive::chain::axes::{DayAxes, scan_day_axes};
use crate::archive::chain::columns::{Column, PriceField, QuantityField};
use crate::archive::chain::day::{
    AxisRow, DayColumns, FrameRow, Layout, SIDES, price_slot, quantity_slot,
};
use crate::archive::chain::frame::ChainFrame;
use crate::archive::chain::scan::{SegmentScan, scan_stream_with};
use crate::archive::error::{DayError, FileError};
use crate::archive::layout::{ChainDayFiles, SegmentFile, Underlying, chain_day_files};
use crate::archive::order::FrameRef;
use crate::archive::source;
use crate::exchange::UnderlyingKind;
use std::io::{self, Read};
use std::mem::size_of;
use std::path::Path;
use time::Date;

#[derive(Debug)]
pub struct DayPlan {
    files: ChainDayFiles,
    axes: DayAxes,
    pub(super) day: DayColumns,
}

impl DayPlan {
    pub fn heap_bytes(&self) -> usize {
        let layout = &self.day.layout;
        self.day.heap_bytes()
            + layout.cells
                * (layout.price_columns * size_of::<i32>()
                    + layout.quantity_columns * size_of::<u32>())
    }

    pub fn build(self) -> Result<DayColumns, DayError> {
        self.build_reading(|file| source::open(&file.path).map(|opened| opened.reader))
    }

    pub(crate) fn build_reading<R: Read>(
        self,
        mut reopen: impl FnMut(&SegmentFile) -> io::Result<R>,
    ) -> Result<DayColumns, DayError> {
        let Self {
            files,
            axes,
            mut day,
        } = self;
        let layout = day.layout;
        day.prices = vec![0; layout.price_columns * layout.cells];
        day.quantities = vec![0; layout.quantity_columns * layout.cells];
        for (segment, file) in files.segments.iter().enumerate() {
            let reader = reopen(file).map_err(|error| refused(file, error.to_string()))?;
            day.fill(segment, file, reader, &axes)?;
        }
        day.settle_wide();
        Ok(day)
    }
}

pub fn files_of_day(
    root: &Path,
    underlying: Underlying,
    date: Date,
) -> Result<ChainDayFiles, DayError> {
    chain_day_files(root, underlying, date)
        .map_err(|error| DayError::Listing(error.to_string()))?
        .ok_or_else(|| DayError::Missing {
            underlying: underlying.name().to_string(),
            date,
        })
}

pub fn plan_day(files: ChainDayFiles, columns: &[Column]) -> Result<DayPlan, DayError> {
    let axes = scan_day_axes(&files);
    plan_of(files, axes, columns)
}

pub(super) fn plan_of(
    files: ChainDayFiles,
    axes: DayAxes,
    columns: &[Column],
) -> Result<DayPlan, DayError> {
    let scan = axes.scan();
    if let Some(error) = &scan.error {
        return Err(error.clone());
    }
    let header = scan
        .header()
        .expect("a day the scan does not refuse has its header");
    let mut layout = Layout::of(columns);
    let mut frames = Vec::with_capacity(scan.kept.len());
    let (mut axis_rows, mut strikes) = (Vec::new(), Vec::new());
    let mut previous: Option<&[i64]> = None;
    for (kept, axis) in scan.kept.iter().zip(axes.kept_axes()) {
        if previous != Some(axis) {
            axis_rows.push(AxisRow {
                first_strike: strikes.len() as u32,
                width: axis.len() as u32,
            });
            strikes.extend_from_slice(axis);
            previous = Some(axis);
        }
        frames.push(FrameRow {
            timestamp_ms: kept.timestamp_ms,
            spot: 0,
            vix: 0,
            axis: (axis_rows.len() - 1) as u32,
            first_cell: layout.cells as u32,
        });
        layout.cells += axis.len();
    }
    frames.shrink_to_fit();
    axis_rows.shrink_to_fit();
    strikes.shrink_to_fit();
    let day = DayColumns {
        underlying: scan.underlying,
        kind: UnderlyingKind::Index,
        date: scan.date,
        expiry_date: header.expiry_date,
        axis_untrusted: scan.axis_untrusted(),
        duplicates: scan.duplicates,
        refused_frames: scan.refused_frames(),
        layout,
        frames,
        axes: axis_rows,
        strikes,
        prices: Vec::new(),
        quantities: Vec::new(),
        wide_prices: Vec::new(),
        wide_quantities: Vec::new(),
    };
    Ok(DayPlan { files, axes, day })
}

impl DayColumns {
    fn fill(
        &mut self,
        segment: usize,
        file: &SegmentFile,
        reader: impl Read,
        axes: &DayAxes,
    ) -> Result<(), DayError> {
        let planned = &axes.scan().segments[segment];
        let entries = &planned.entries;
        let expected_header = planned.header.as_ref();
        let kept = kept_positions(&axes.scan().kept, segment, entries.len());
        let mut scan = SegmentScan::empty(file);
        let (mut valid, mut differs) = (0, false);
        let (underlying, date) = (self.underlying, self.date);
        scan_stream_with(
            &mut scan,
            reader,
            underlying,
            date,
            &mut |entry, payload, header| {
                if expected_header.is_none_or(|expected| {
                    header.schema_version != expected.schema_version
                        || header.trading_date != expected.trading_date
                        || header.underlying != expected.underlying
                        || header.expiry_date != expected.expiry_date
                        || header.header_axis != expected.header_axis
                }) || entries.get(valid) != Some(entry)
                {
                    differs = true;
                } else if let Some(position) = kept[valid] {
                    self.project(
                        position,
                        &ChainFrame::validated(payload, header, entry.width),
                    );
                }
                valid += 1;
            },
        );
        if let Some(error) = scan.error {
            return Err(DayError::FileRefused {
                file: file.relative.clone(),
                error,
            });
        }
        if differs || valid != entries.len() || scan.fingerprint != planned.fingerprint {
            return Err(refused(
                file,
                "it changed between its two reads".to_string(),
            ));
        }
        Ok(())
    }

    fn project(&mut self, position: usize, frame: &ChainFrame<'_>) {
        let row = &mut self.frames[position];
        row.spot = frame.spot().unwrap_or(0);
        row.vix = frame.vix().unwrap_or(0);
        let (first, layout) = (row.first_cell as usize, self.layout);
        each_cell(&layout, frame, |column, strike, raw| {
            let at = column * layout.cells + first + strike;
            match raw {
                Raw::Price(raw) => self.put_price(at, raw),
                Raw::Quantity(raw) => self.put_quantity(at, raw),
            }
        });
    }
}

#[derive(Debug, Clone, Copy)]
pub(super) enum Raw {
    Price(i64),
    Quantity(u64),
}

pub(super) fn each_cell(
    layout: &Layout,
    frame: &ChainFrame<'_>,
    mut put: impl FnMut(usize, usize, Raw),
) {
    for side in SIDES {
        for field in PriceField::ALL {
            let Some(column) = layout.price_slots[price_slot(field, side)] else {
                continue;
            };
            for strike in 0..frame.width() {
                let raw = frame.price(side, field, strike).unwrap_or(0);
                put(usize::from(column), strike, Raw::Price(raw));
            }
        }
        for field in QuantityField::ALL {
            let Some(column) = layout.quantity_slots[quantity_slot(field, side)] else {
                continue;
            };
            for strike in 0..frame.width() {
                let raw = frame.quantity(side, field, strike);
                put(usize::from(column), strike, Raw::Quantity(raw));
            }
        }
    }
}

pub(crate) fn kept_positions(
    kept: &[FrameRef],
    segment: usize,
    entries: usize,
) -> Vec<Option<usize>> {
    let mut positions = vec![None; entries];
    for (position, frame) in kept.iter().enumerate() {
        if frame.segment == segment {
            positions[frame.entry] = Some(position);
        }
    }
    positions
}

pub(crate) fn refused(file: &SegmentFile, detail: String) -> DayError {
    DayError::FileRefused {
        file: file.relative.clone(),
        error: FileError::Read(detail),
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/chain/plan.rs"]
mod tests;
