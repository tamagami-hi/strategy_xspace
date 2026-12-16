use super::Error;
use super::block::{Block, Kind};
use super::grid::{Axis, GridError, SourceGrid};
use super::manifest::SourceManifest;
use super::transcode::{Frames, Job, Place, TranscodeError, captured, write_source};
use crate::archive::chain::columns::{Column, PriceField, QuantityField};
use crate::archive::cursor::Cursor;
use crate::archive::layout::{MatrixDayFiles, MatrixKind};
use crate::archive::matrix::columns::{
    BookSide, DEPTH_LEVELS, DepthField, LEGS, Leg, MatrixPrice, MatrixQuantity,
};
use crate::archive::matrix::frame::MatrixFrame;
use crate::archive::matrix::plan::matrix_files_of_day;
use crate::archive::matrix::scan::{MatrixDayScan, MatrixFormat, scan_matrix_day};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum MatrixField {
    Price(MatrixPrice),
    Quantity(MatrixQuantity),
    Depth(BookSide, DepthField, usize),
}

impl MatrixField {
    pub(super) fn all() -> Vec<Self> {
        let mut fields: Vec<Self> = MatrixPrice::ALL.into_iter().map(Self::Price).collect();
        fields.extend(MatrixQuantity::ALL.into_iter().map(Self::Quantity));
        for level in 0..DEPTH_LEVELS {
            for side in BookSide::ALL {
                for depth in DepthField::ALL {
                    fields.push(Self::Depth(side, depth, level));
                }
            }
        }
        fields
    }

    pub(super) fn name(self) -> String {
        match self {
            Self::Price(price) => column_of_price(price).name().to_string(),
            Self::Quantity(quantity) => column_of_quantity(quantity).name().to_string(),
            Self::Depth(side, depth, level) => depth_name(side, depth, level),
        }
    }

    fn kind(self) -> Kind {
        match self {
            Self::Price(_) | Self::Depth(_, DepthField::Price, _) => Kind::Price,
            Self::Quantity(_) | Self::Depth(..) => Kind::Quantity,
        }
    }
}

fn column_of_price(price: MatrixPrice) -> Column {
    Column::Price(match price {
        MatrixPrice::Ltp => PriceField::Ltp,
        MatrixPrice::OhlcOpen => PriceField::OhlcOpen,
        MatrixPrice::OhlcHigh => PriceField::OhlcHigh,
        MatrixPrice::OhlcLow => PriceField::OhlcLow,
        MatrixPrice::OhlcClose => PriceField::OhlcClose,
    })
}

fn column_of_quantity(quantity: MatrixQuantity) -> Column {
    Column::Quantity(match quantity {
        MatrixQuantity::Oi => QuantityField::Oi,
        MatrixQuantity::Volume => QuantityField::Volume,
        MatrixQuantity::BuyQuantity => QuantityField::BuyQuantity,
        MatrixQuantity::SellQuantity => QuantityField::SellQuantity,
        MatrixQuantity::OiDayHigh => QuantityField::OiDayHigh,
        MatrixQuantity::OiDayLow => QuantityField::OiDayLow,
    })
}

fn depth_name(side: BookSide, depth: DepthField, level: usize) -> String {
    let side = match side {
        BookSide::Bid => "bid",
        BookSide::Ask => "ask",
    };
    match (depth, level) {
        (DepthField::Price, 0) => side.to_string(),
        (DepthField::Quantity, 0) => format!("{side}_qty"),
        (DepthField::Price, _) => format!("{side}_price_{level}"),
        (DepthField::Quantity, _) => format!("{side}_qty_{level}"),
        (DepthField::Orders, _) => format!("{side}_orders_{level}"),
    }
}

pub fn transcode_matrix(
    job: &Job<'_>,
    kind: MatrixKind,
) -> Result<(String, SourceManifest), TranscodeError> {
    let files = matrix_files_of_day(job.build.archive(), kind, job.build.date())?;
    let scan = scan_matrix_day(&files);
    let mut grid = SourceGrid::matrix(&scan, job.limit)?;
    grid.lots = lots_of(&scan, &grid)?;
    let provenance = captured(job, &files.segments, &scan.segments)?;
    let mut frames = MatrixFrames::new(&files, &scan, &grid)?;
    let fields = MatrixField::all();
    let (artifacts, emitted) = write_source(job, &grid, &scan.kept, &fields, &mut frames)?;
    let manifest = SourceManifest::new(&grid, provenance, artifacts, emitted)?;
    Ok((grid.source().to_string(), manifest))
}

pub(super) type RowSecurities = [Option<u32>; LEGS];

struct MatrixFrames<'a> {
    files: &'a MatrixDayFiles,
    scan: &'a MatrixDayScan,
    grid: &'a SourceGrid,
    securities: Vec<Vec<RowSecurities>>,
    cursors: Vec<Cursor<'a, MatrixFormat>>,
}

impl<'a> MatrixFrames<'a> {
    fn new(
        files: &'a MatrixDayFiles,
        scan: &'a MatrixDayScan,
        grid: &'a SourceGrid,
    ) -> Result<Self, TranscodeError> {
        let securities = grid.axes.iter().map(rows_of).collect::<Result<_, _>>()?;
        let mut frames = Self {
            files,
            scan,
            grid,
            securities,
            cursors: Vec::new(),
        };
        frames.rewind();
        Ok(frames)
    }
}

pub(super) fn rows_of(axis: &Axis) -> Result<Vec<RowSecurities>, GridError> {
    let rows = axis.rows().ok_or(GridError::Grid)?;
    Ok(rows
        .iter()
        .map(|row| {
            let mut legs = [None; LEGS];
            legs[Leg::Spot.wire_index()] = Some(row.spot);
            for (position, (_, slot)) in row.futures.iter().enumerate() {
                legs[position + 1] = Some(*slot);
            }
            legs
        })
        .collect())
}

pub(super) fn lots_of(
    scan: &MatrixDayScan,
    grid: &SourceGrid,
) -> Result<Vec<Option<u32>>, TranscodeError> {
    let mut lots: Vec<Option<Option<u32>>> = vec![None; grid.keys().len()];
    let mut seen = vec![false; scan.segments.len()];
    let mut axes = grid.axes.iter();
    for frame in &scan.kept {
        if std::mem::replace(&mut seen[frame.segment], true) {
            continue;
        }
        let header = scan.segments[frame.segment]
            .header
            .as_ref()
            .ok_or(GridError::Grid)?;
        let rows = axes.next().and_then(Axis::rows).ok_or(GridError::Grid)?;
        for (row, listed) in rows.iter().zip(&header.rows) {
            let futures = row.futures.iter().zip(&listed.futures);
            let given = std::iter::once((row.spot, listed.lot_size))
                .chain(futures.map(|((_, slot), future)| (*slot, Some(future.lot_size))));
            for (slot, lot) in given {
                match lots[slot as usize] {
                    Some(held) if held != lot => {
                        return Err(TranscodeError::LotSegmentsDisagree {
                            key: grid.keys().key(slot).ok_or(GridError::Grid)?,
                            date: grid.date(),
                        });
                    }
                    _ => lots[slot as usize] = Some(lot),
                }
            }
        }
    }
    Ok(lots.into_iter().map(Option::flatten).collect())
}

impl Frames for MatrixFrames<'_> {
    type Field = MatrixField;

    fn describe(field: MatrixField) -> (String, Kind) {
        (field.name(), field.kind())
    }

    fn rewind(&mut self) {
        let (kind, date) = (self.files.kind, self.files.date);
        self.cursors = self
            .files
            .segments
            .iter()
            .zip(&self.scan.segments)
            .map(|(file, scan)| Cursor::new(file, scan, MatrixFormat { kind, date }))
            .collect();
    }

    fn project(
        &mut self,
        place: Place,
        fields: &[MatrixField],
        blocks: &mut [Block],
    ) -> Result<(), TranscodeError> {
        let located = self.cursors[place.segment].frame(place.entry)?;
        let frame = MatrixFrame::validated(located.payload, located.header);
        let axis = self.grid.captures[place.capture].axis as usize;
        let rows = &self.securities[axis];
        if rows.len() != frame.rows() {
            return Err(TranscodeError::Axis);
        }
        for (field, block) in fields.iter().zip(blocks.iter_mut()) {
            project_field(&frame, rows, place.second, *field, block)?;
        }
        Ok(())
    }
}

fn project_field(
    frame: &MatrixFrame<'_>,
    rows: &[RowSecurities],
    second: u32,
    field: MatrixField,
    block: &mut Block,
) -> Result<(), Error> {
    for (row, legs) in rows.iter().enumerate() {
        for leg in Leg::ALL {
            let Some(security) = legs[leg.wire_index()] else {
                continue;
            };
            match field {
                MatrixField::Price(price) => {
                    block.set_price(security, second, frame.price(leg, price, row))?
                }
                MatrixField::Quantity(quantity) => {
                    if let Some(value) = frame.quantity(leg, quantity, row) {
                        block.set_quantity(security, second, value)?;
                    }
                }
                MatrixField::Depth(side, DepthField::Price, level) => {
                    block.set_price(security, second, frame.depth_price(leg, side, level, row))?
                }
                MatrixField::Depth(side, DepthField::Quantity, level) => {
                    if let Some(value) = frame.depth_quantity(leg, side, level, row) {
                        block.set_quantity(security, second, value)?;
                    }
                }
                MatrixField::Depth(side, DepthField::Orders, level) => {
                    if let Some(value) = frame.depth_orders(leg, side, level, row) {
                        block.set_quantity(security, second, u64::from(value))?;
                    }
                }
            }
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/transcode_matrix.rs"]
mod tests;
