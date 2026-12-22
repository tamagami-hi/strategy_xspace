use crate::archive::chain::columns::{Column, PriceField, QuantityField};
use crate::archive::chain::plan::{kept_positions, refused};
use crate::archive::error::DayError;
use crate::archive::layout::{MatrixDayFiles, MatrixKind, SegmentFile, matrix_day_files};
use crate::archive::matrix::columns::{BookSide, LEGS, Leg, MatrixPrice, MatrixQuantity};
use crate::archive::matrix::day::{FrameRow, MatrixDay, RowLegs};
use crate::archive::matrix::frame::MatrixFrame;
use crate::archive::matrix::header::MatrixRow;
use crate::archive::matrix::scan::{
    MatrixDayScan, MatrixSegmentScan, scan_matrix_day, scan_matrix_stream,
};
use crate::archive::source;
use std::io::{self, Read};
use std::mem::size_of;
use std::path::Path;
use time::Date;

#[derive(Debug)]
pub struct MatrixPlan {
    files: MatrixDayFiles,
    scan: MatrixDayScan,
    positions: Vec<Option<usize>>,
    day: MatrixDay,
}

impl MatrixPlan {
    pub fn heap_bytes(&self) -> usize {
        let day = &self.day;
        let cells = day.frames.len() * day.symbols.len() * LEGS;
        day.heap_bytes()
            + cells
                * (day.prices.len() * size_of::<i64>() + day.quantities.len() * size_of::<u64>())
    }

    pub fn build(self) -> Result<MatrixDay, DayError> {
        self.build_reading(|file| source::open(&file.path).map(|opened| opened.reader))
    }

    pub(super) fn holds_frames(&self, timestamps: &[u64]) -> bool {
        self.scan.kept.len() == timestamps.len()
            && self
                .scan
                .kept
                .iter()
                .zip(timestamps)
                .all(|(kept, timestamp)| kept.timestamp_ms == *timestamp)
    }

    pub(super) fn with_cells(self, price_cells: Vec<i64>, quantity_cells: Vec<u64>) -> MatrixDay {
        MatrixDay {
            price_cells,
            quantity_cells,
            ..self.day
        }
    }

    pub(crate) fn build_reading<R: Read>(
        self,
        mut reopen: impl FnMut(&SegmentFile) -> io::Result<R>,
    ) -> Result<MatrixDay, DayError> {
        let Self {
            files,
            scan,
            positions,
            mut day,
        } = self;
        let cells = day.frames.len() * day.symbols.len() * LEGS;
        day.price_cells = vec![0; cells * day.prices.len()];
        day.quantity_cells = vec![0; cells * day.quantities.len()];
        let rows = day.symbols.len();
        for (segment, file) in files.segments.iter().enumerate() {
            let reader = reopen(file).map_err(|error| refused(file, error.to_string()))?;
            let at = &positions[segment * rows..(segment + 1) * rows];
            day.fill(segment, file, reader, &scan, at)?;
        }
        Ok(day)
    }
}

pub fn matrix_files_of_day(
    root: &Path,
    kind: MatrixKind,
    date: Date,
) -> Result<MatrixDayFiles, DayError> {
    matrix_day_files(root, kind, date)
        .map_err(|error| DayError::Listing(error.to_string()))?
        .ok_or_else(|| DayError::Missing {
            underlying: kind.folder().to_string(),
            date,
        })
}

pub fn plan_matrix_day(
    files: MatrixDayFiles,
    symbols: &[String],
    columns: &[Column],
) -> Result<MatrixPlan, DayError> {
    let scan = scan_matrix_day(&files);
    plan_of(files, scan, symbols, columns)
}

pub(super) fn plan_of(
    files: MatrixDayFiles,
    scan: MatrixDayScan,
    symbols: &[String],
    columns: &[Column],
) -> Result<MatrixPlan, DayError> {
    if let Some(error) = &scan.error {
        return Err(error.clone());
    }
    let (prices, quantities) = split_columns(columns);
    let mut rows = Vec::with_capacity(scan.segments.len() * symbols.len());
    let mut positions = Vec::with_capacity(rows.capacity());
    for segment in &scan.segments {
        let header = segment
            .header
            .as_ref()
            .expect("a segment of a day the scan does not refuse has its header");
        for symbol in symbols {
            let position = header.rows.iter().position(|row| row.symbol == *symbol);
            rows.push(position.map_or_else(RowLegs::default, |at| legs_of(&header.rows[at])));
            positions.push(position);
        }
    }
    let frames = scan
        .kept
        .iter()
        .map(|kept| FrameRow {
            timestamp_ms: kept.timestamp_ms,
            segment: kept.segment as u32,
        })
        .collect();
    let day = MatrixDay {
        kind: files.kind,
        date: files.date,
        duplicates: scan.duplicates,
        refused_frames: scan.refused_frames(),
        symbols: symbols.to_vec(),
        prices,
        quantities,
        frames,
        rows,
        price_cells: Vec::new(),
        quantity_cells: Vec::new(),
        futures_exchange: None,
    };
    Ok(MatrixPlan {
        files,
        scan,
        positions,
        day,
    })
}

pub(super) fn split_columns(columns: &[Column]) -> (Vec<PriceField>, Vec<QuantityField>) {
    let (mut prices, mut quantities) = (Vec::new(), Vec::new());
    for column in columns {
        match *column {
            Column::Price(field) if !prices.contains(&field) => prices.push(field),
            Column::Quantity(field) if !quantities.contains(&field) => quantities.push(field),
            _ => {}
        }
    }
    prices.shrink_to_fit();
    quantities.shrink_to_fit();
    (prices, quantities)
}

fn legs_of(row: &MatrixRow) -> RowLegs {
    let mut legs = RowLegs {
        listed: true,
        spot_lot: row.lot_size,
        ..RowLegs::default()
    };
    let slots = legs.futures.iter_mut().zip(legs.future_lots.iter_mut());
    for ((expiry, lot), future) in slots.zip(&row.futures) {
        *expiry = Some(future.expiry);
        *lot = Some(future.lot_size);
    }
    legs
}

impl MatrixDay {
    fn fill(
        &mut self,
        segment: usize,
        file: &SegmentFile,
        reader: impl Read,
        planned: &MatrixDayScan,
        positions: &[Option<usize>],
    ) -> Result<(), DayError> {
        let original = &planned.segments[segment];
        let entries = &original.entries;
        let expected_header = original.header.as_ref();
        let kept = kept_positions(&planned.kept, segment, entries.len());
        let mut scan = MatrixSegmentScan::empty(file);
        let (mut valid, mut differs) = (0, false);
        let (kind, date) = (self.kind, self.date);
        scan_matrix_stream(
            &mut scan,
            reader,
            kind,
            date,
            &mut |entry, payload, header| {
                if expected_header.is_none_or(|expected| {
                    header.trading_date != expected.trading_date || header.rows != expected.rows
                }) || entries.get(valid) != Some(entry)
                {
                    differs = true;
                } else if let Some(frame) = kept[valid] {
                    self.project(frame, &MatrixFrame::validated(payload, header), positions);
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
        if differs || valid != entries.len() || scan.fingerprint != original.fingerprint {
            return Err(refused(
                file,
                "it changed between its two reads".to_string(),
            ));
        }
        Ok(())
    }

    pub(super) fn project(
        &mut self,
        frame: usize,
        matrix: &MatrixFrame<'_>,
        positions: &[Option<usize>],
    ) {
        for (row, position) in positions.iter().enumerate() {
            let Some(position) = *position else {
                continue;
            };
            for leg in Leg::ALL {
                if !matrix.holds(leg, position) {
                    continue;
                }
                let cell = self.cell(frame, row, leg);
                for (column, field) in self.prices.iter().enumerate() {
                    let value = price_of(matrix, leg, *field, position);
                    self.price_cells[cell * self.prices.len() + column] = value.unwrap_or(0);
                }
                for (column, field) in self.quantities.iter().enumerate() {
                    let value = quantity_of(matrix, leg, *field, position);
                    self.quantity_cells[cell * self.quantities.len() + column] = value.unwrap_or(0);
                }
            }
        }
    }
}

pub(crate) fn price_of(
    matrix: &MatrixFrame<'_>,
    leg: Leg,
    field: PriceField,
    row: usize,
) -> Option<i64> {
    let scalar = |price| matrix.price(leg, price, row);
    match field {
        PriceField::Ltp => scalar(MatrixPrice::Ltp),
        PriceField::Bid => matrix.depth_price(leg, BookSide::Bid, 0, row),
        PriceField::Ask => matrix.depth_price(leg, BookSide::Ask, 0, row),
        PriceField::OhlcOpen => scalar(MatrixPrice::OhlcOpen),
        PriceField::OhlcHigh => scalar(MatrixPrice::OhlcHigh),
        PriceField::OhlcLow => scalar(MatrixPrice::OhlcLow),
        PriceField::OhlcClose => scalar(MatrixPrice::OhlcClose),
    }
}

pub(crate) fn quantity_of(
    matrix: &MatrixFrame<'_>,
    leg: Leg,
    field: QuantityField,
    row: usize,
) -> Option<u64> {
    let scalar = |quantity| matrix.quantity(leg, quantity, row);
    match field {
        QuantityField::Oi => scalar(MatrixQuantity::Oi),
        QuantityField::Volume => scalar(MatrixQuantity::Volume),
        QuantityField::BuyQuantity => scalar(MatrixQuantity::BuyQuantity),
        QuantityField::SellQuantity => scalar(MatrixQuantity::SellQuantity),
        QuantityField::BidQty => matrix.depth_quantity(leg, BookSide::Bid, 0, row),
        QuantityField::AskQty => matrix.depth_quantity(leg, BookSide::Ask, 0, row),
        QuantityField::OiDayHigh => scalar(MatrixQuantity::OiDayHigh),
        QuantityField::OiDayLow => scalar(MatrixQuantity::OiDayLow),
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/matrix/plan.rs"]
mod tests;
