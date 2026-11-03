use crate::archive::chain::axes::{DayAxes, scan_day_axes};
use crate::archive::chain::columns::{Column, PriceField, QuantityField};
use crate::archive::chain::day::{
    AxisRow, DayColumns, FrameRow, Layout, PRICE_SLOTS, QUANTITY_SLOTS, SIDES, WIDE_PRICE,
    WIDE_QUANTITY, Wide, price_slot, quantity_slot,
};
use crate::archive::chain::frame::ChainFrame;
use crate::archive::chain::scan::{SegmentScan, scan_stream_with};
use crate::archive::error::{DayError, FileError};
use crate::archive::layout::{ChainDayFiles, SegmentFile, Underlying, chain_day_files};
use crate::archive::order::FrameRef;
use crate::archive::source;
use std::io::{self, Read};
use std::mem::size_of;
use std::path::Path;
use time::Date;

#[derive(Debug)]
pub struct DayPlan {
    files: ChainDayFiles,
    axes: DayAxes,
    day: DayColumns,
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
        day.wide_prices.sort_unstable_by_key(|wide| wide.cell);
        day.wide_quantities.sort_unstable_by_key(|wide| wide.cell);
        day.wide_prices.shrink_to_fit();
        day.wide_quantities.shrink_to_fit();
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
    let scan = axes.scan();
    if let Some(error) = &scan.error {
        return Err(error.clone());
    }
    let header = scan
        .header()
        .expect("a day the scan does not refuse has its header");
    let mut layout = Layout {
        cells: 0,
        price_slots: [None; PRICE_SLOTS],
        quantity_slots: [None; QUANTITY_SLOTS],
        price_columns: 0,
        quantity_columns: 0,
    };
    for column in columns {
        for side in SIDES {
            let (slot, count) = match *column {
                Column::Price(field) => (
                    &mut layout.price_slots[price_slot(field, side)],
                    &mut layout.price_columns,
                ),
                Column::Quantity(field) => (
                    &mut layout.quantity_slots[quantity_slot(field, side)],
                    &mut layout.quantity_columns,
                ),
            };
            if slot.is_none() {
                *slot = Some(*count as u8);
                *count += 1;
            }
        }
    }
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
        let first = row.first_cell as usize;
        for side in SIDES {
            for field in PriceField::ALL {
                let Some(column) = self.layout.price_slots[price_slot(field, side)] else {
                    continue;
                };
                for strike in 0..frame.width() {
                    let at = usize::from(column) * self.layout.cells + first + strike;
                    let raw = frame.price(side, field, strike).unwrap_or(0);
                    self.prices[at] = match i32::try_from(raw) {
                        Ok(narrow) if narrow != WIDE_PRICE => narrow,
                        _ => {
                            self.wide_prices.push(Wide {
                                cell: at as u32,
                                value: raw,
                            });
                            WIDE_PRICE
                        }
                    };
                }
            }
            for field in QuantityField::ALL {
                let Some(column) = self.layout.quantity_slots[quantity_slot(field, side)] else {
                    continue;
                };
                for strike in 0..frame.width() {
                    let at = usize::from(column) * self.layout.cells + first + strike;
                    let raw = frame.quantity(side, field, strike);
                    self.quantities[at] = match u32::try_from(raw) {
                        Ok(narrow) if narrow != WIDE_QUANTITY => narrow,
                        _ => {
                            self.wide_quantities.push(Wide {
                                cell: at as u32,
                                value: raw,
                            });
                            WIDE_QUANTITY
                        }
                    };
                }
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
