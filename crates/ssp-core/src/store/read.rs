use super::Error;
use super::block::{Kind, Lane};
use super::budget::Pin;
use super::column::{ColumnFile, Shape};
use super::grid::{Capture, GridError, SourceGrid};
use super::manifest::ManifestError;
use super::publication::LocatedSource;
use super::publication_files::metadata_bytes;
use super::transcode_matrix::{RowSecurities, rows_of};
use crate::archive::chain::columns::Column;
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::assembly::{ListedLegs, ListedLots, MatrixAssembly, MatrixIdentity};
use crate::archive::matrix::columns::Leg;
use crate::archive::matrix::day::MatrixDay;
use crate::archive::matrix::header::MAX_FUTURES;
use std::fs::File;
use std::ops::Range;
use time::Date;

#[derive(Debug, thiserror::Error)]
pub enum ReadError {
    #[error(transparent)]
    Manifest(#[from] ManifestError),
    #[error(transparent)]
    Grid(#[from] GridError),
    #[error(transparent)]
    Block(#[from] Error),
    #[error("{0} is not this kind of stored source")]
    Source(String),
    #[error("the stored source holds no frames")]
    Empty,
    #[error("{0} disagrees with its source's grid")]
    Column(String),
    #[error("a listed quantity of {0} is unknown")]
    Quantity(String),
}

impl ReadError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Manifest(_) => "manifest",
            Self::Grid(_) => "grid",
            Self::Block(_) => "block",
            Self::Source(_) => "source",
            Self::Empty => "empty",
            Self::Column(_) => "column",
            Self::Quantity(_) => "quantity",
        }
    }
}

#[derive(Debug)]
pub struct StoredSource {
    place: LocatedSource,
    pub(super) grid: SourceGrid,
    pub(super) source: String,
    pub(super) limit: usize,
    _pin: Pin,
}

impl StoredSource {
    pub fn open(
        place: LocatedSource,
        source: &str,
        date: Date,
        limit: usize,
    ) -> Result<Self, ReadError> {
        let pin = Pin::take(&place.root)?;
        let read = |name: &str| metadata_bytes(&place.file(name)?, limit);
        let (grid, times, keys) = (read("grid.bin")?, read("ts_ms.col")?, read("keys.bin")?);
        let grid = SourceGrid::read(source, date, &place.manifest, [&grid, &times, &keys], limit)?;
        pin.touch();
        Ok(Self {
            place,
            grid,
            source: source.to_string(),
            limit,
            _pin: pin,
        })
    }

    pub fn generation(&self) -> &str {
        &self.place.generation
    }

    pub fn grid(&self) -> &SourceGrid {
        &self.grid
    }

    pub fn limit(&self) -> usize {
        self.limit
    }

    pub fn column(&self, field: &str) -> Result<ColumnFile<File>, ReadError> {
        let path = self.place.file(&format!("{field}.col"))?;
        let file = File::open(path).map_err(ManifestError::from)?;
        let column = ColumnFile::parse(file)?;
        if Shape::of(&self.grid) != Some(column.shape()) {
            return Err(ReadError::Column(field.to_string()));
        }
        Ok(column)
    }

    pub fn plan_matrix(
        &self,
        symbols: &[String],
        columns: &[Column],
    ) -> Result<StoredMatrixPlan<'_>, ReadError> {
        let kind = MatrixKind::from_folder(&self.source)
            .ok_or_else(|| ReadError::Source(self.source.clone()))?;
        let identity = MatrixIdentity {
            kind,
            date: self.grid.date(),
            duplicates: self.grid.duplicates(),
            refused_frames: self.grid.refused_frames(),
        };
        let mut legs: Vec<ListedLegs> = Vec::new();
        let mut lots: Vec<ListedLots> = Vec::new();
        let mut places: Vec<Option<usize>> = Vec::new();
        for axis in &self.grid.axes {
            let rows = axis.rows().ok_or(GridError::Grid)?;
            for symbol in symbols {
                let at = rows.iter().position(|row| row.symbol == *symbol);
                places.push(at);
                let mut futures = [None; MAX_FUTURES];
                let mut future_lots = [None; MAX_FUTURES];
                let spot_lot = at.and_then(|at| self.grid.lot(rows[at].spot));
                for (position, (expiry, slot)) in
                    at.iter().flat_map(|at| &rows[*at].futures).enumerate()
                {
                    futures[position] = Some(*expiry);
                    future_lots[position] = self.grid.lot(*slot);
                }
                legs.push(at.map(|_| futures));
                lots.push((spot_lot, future_lots));
            }
        }
        let mut assembly = MatrixAssembly::new(identity, symbols, columns, self.frames(), &legs);
        assembly.set_lots(&lots);
        let mut asked: Vec<Column> = Vec::with_capacity(columns.len());
        for column in columns {
            if !asked.contains(column) {
                asked.push(*column);
            }
        }
        Ok(StoredMatrixPlan {
            stored: self,
            columns: asked,
            symbols: symbols.len(),
            places,
            assembly,
        })
    }

    pub(super) fn frames(&self) -> impl Iterator<Item = (u64, u32)> + '_ {
        self.grid
            .captures
            .iter()
            .map(|capture| (capture.timestamp_ms, capture.axis))
    }

    pub(super) fn each_strip<T: Copy>(
        &self,
        field: &str,
        kind: Kind,
        lanes: &[Vec<(u32, T)>],
        mut visit: impl FnMut(Strip<'_, T>) -> Result<(), ReadError>,
    ) -> Result<(), ReadError> {
        let column = self.column(field)?;
        if column.kind() != kind {
            return Err(ReadError::Column(field.to_string()));
        }
        let (shape, capacity) = (column.shape(), column.encoding().capacity);
        let captures = &self.grid.captures;
        let mut frame = 0;
        for index in 0..shape.blocks(capacity) {
            let block = column.block(index, self.limit)?;
            let start = shape.first + index * capacity;
            let end = start + block.layout().seconds();
            while frame < captures.len() && captures[frame].second < end {
                let axis = captures[frame].axis;
                let run = captures[frame..]
                    .iter()
                    .position(|capture| capture.second >= end || capture.axis != axis)
                    .map_or(captures.len(), |count| frame + count);
                for &(security, target) in lanes.get(axis as usize).ok_or(GridError::Grid)? {
                    visit(Strip {
                        target,
                        frames: frame..run,
                        lane: block.lane(kind, security)?,
                        captures,
                        start,
                    })?;
                }
                frame = run;
            }
        }
        Ok(())
    }
}

pub(super) struct Strip<'a, T> {
    pub(super) target: T,
    pub(super) frames: Range<usize>,
    lane: Lane<'a>,
    captures: &'a [Capture],
    start: u32,
}

impl<T> Strip<'_, T> {
    pub(super) fn price(&self, frame: usize) -> Option<i64> {
        self.lane.price(self.captures[frame].second - self.start)
    }

    pub(super) fn quantity(&self, frame: usize) -> Option<u64> {
        self.lane.quantity(self.captures[frame].second - self.start)
    }
}

pub(super) fn sorted<T>(mut lanes: Vec<(u32, T)>) -> Vec<(u32, T)> {
    lanes.sort_by_key(|(security, _)| *security);
    lanes
}

pub(super) fn kind_of(column: Column) -> Kind {
    if column.is_price() {
        Kind::Price
    } else {
        Kind::Quantity
    }
}

pub(super) fn known(quantity: Option<u64>, column: Column) -> Result<u64, ReadError> {
    quantity.ok_or_else(|| ReadError::Quantity(column.name().to_string()))
}

pub struct StoredMatrixPlan<'a> {
    stored: &'a StoredSource,
    columns: Vec<Column>,
    symbols: usize,
    places: Vec<Option<usize>>,
    assembly: MatrixAssembly,
}

impl StoredMatrixPlan<'_> {
    pub fn heap_bytes(&self) -> usize {
        self.assembly.heap_bytes()
    }

    pub fn build(self) -> Result<MatrixDay, ReadError> {
        let Self {
            stored,
            columns,
            symbols,
            places,
            mut assembly,
        } = self;
        let grid = &stored.grid;
        let rows: Vec<Vec<RowSecurities>> =
            grid.axes.iter().map(rows_of).collect::<Result<_, _>>()?;
        let lanes: Vec<Vec<(u32, (usize, Leg))>> = rows
            .iter()
            .enumerate()
            .map(|(axis, listed)| {
                let mut lanes = Vec::new();
                for (row, at) in places[axis * symbols..(axis + 1) * symbols]
                    .iter()
                    .enumerate()
                {
                    let Some(at) = at else {
                        continue;
                    };
                    for leg in Leg::ALL {
                        if let Some(security) = listed[*at][leg.wire_index()] {
                            lanes.push((security, (row, leg)));
                        }
                    }
                }
                sorted(lanes)
            })
            .collect();
        assembly.allocate();
        for column in columns {
            stored.each_strip(column.name(), kind_of(column), &lanes, |strip| {
                let (row, leg) = strip.target;
                for frame in strip.frames.clone() {
                    match column {
                        Column::Price(field) => {
                            assembly.set_price(frame, row, leg, field, strip.price(frame));
                        }
                        Column::Quantity(field) => {
                            let quantity = known(strip.quantity(frame), column)?;
                            assembly.set_quantity(frame, row, leg, field, quantity);
                        }
                    }
                }
                Ok(())
            })?;
        }
        Ok(assembly.finish())
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/read.rs"]
pub(crate) mod tests;
