use super::Error;
use super::block::{Block, Kind};
use super::budget::Pin;
use super::column::{ColumnFile, Shape};
use super::grid::{GridError, SourceGrid};
use super::manifest::ManifestError;
use super::publication::LocatedSource;
use super::publication_files::metadata_bytes;
use super::transcode::securities_of;
use super::transcode_matrix::{RowSecurities, rows_of};
use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{Column, PriceField, Side};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::assembly::{ListedLegs, MatrixAssembly, MatrixIdentity};
use crate::archive::matrix::columns::Leg;
use crate::archive::matrix::day::MatrixDay;
use crate::archive::matrix::header::MAX_FUTURES;
use crate::registry::register::underlying_of;
use std::fs::File;
use time::Date;

const CHAIN_LEADING_IDS: usize = 2;
const SIDES: [Side; 2] = [Side::Call, Side::Put];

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
    grid: SourceGrid,
    source: String,
    limit: usize,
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
        let (grid, times, securities) = (
            read("grid.bin")?,
            read("ts_ms.col")?,
            read("securities.bin")?,
        );
        let grid = SourceGrid::read(
            source,
            date,
            &place.manifest,
            [&grid, &times, &securities],
            limit,
        )?;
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

    pub fn plan_chain(&self, columns: &[Column]) -> Result<StoredChainPlan<'_>, ReadError> {
        let underlying =
            underlying_of(&self.source).ok_or_else(|| ReadError::Source(self.source.clone()))?;
        let first = self.grid.axes.first().ok_or(ReadError::Empty)?;
        let strikes: Vec<&[i64]> = self
            .grid
            .axes
            .iter()
            .map(|axis| axis.strikes().ok_or(GridError::Grid))
            .collect::<Result<_, _>>()?;
        let identity = ChainIdentity {
            underlying,
            date: self.grid.date(),
            expiry_date: first.expiry().ok_or(GridError::Grid)?,
            axis_untrusted: self.grid.axis_untrusted(),
            duplicates: self.grid.duplicates(),
            refused_frames: self.grid.refused_frames(),
        };
        let mut asked: Vec<Column> = Vec::with_capacity(columns.len());
        for column in columns {
            if !asked.contains(column) {
                asked.push(*column);
            }
        }
        let assembly = DayAssembly::new(identity, columns, self.frames(), &strikes);
        Ok(StoredChainPlan {
            stored: self,
            columns: asked,
            assembly,
        })
    }

    pub fn chain_at(&self, capture: usize, columns: &[Column]) -> Result<DayColumns, ReadError> {
        let underlying =
            underlying_of(&self.source).ok_or_else(|| ReadError::Source(self.source.clone()))?;
        let at = self.grid.captures.get(capture).ok_or(ReadError::Empty)?;
        let axis = self
            .grid
            .axes
            .get(at.axis as usize)
            .ok_or(GridError::Grid)?;
        let strikes = axis.strikes().ok_or(GridError::Grid)?;
        let identity = ChainIdentity {
            underlying,
            date: self.grid.date(),
            expiry_date: axis.expiry().ok_or(GridError::Grid)?,
            axis_untrusted: self.grid.axis_untrusted(),
            duplicates: self.grid.duplicates(),
            refused_frames: self.grid.refused_frames(),
        };
        let frames = std::iter::once((at.timestamp_ms, 0));
        let mut assembly = DayAssembly::new(identity, columns, frames, &[strikes]);
        assembly.allocate();
        let held = securities_of(&self.grid, axis.ids())?;
        let place = |column: &ColumnFile<File>| {
            column
                .place(at.second)
                .ok_or_else(|| ReadError::Column(self.source.clone()))
        };
        let ltp = self.column(Column::Price(PriceField::Ltp).name())?;
        let (index, row) = place(&ltp)?;
        let block = ltp.block(index, self.limit)?;
        assembly.set_spot(0, block.price(held[0], row)?);
        assembly.set_vix(0, block.price(held[1], row)?);
        for column in columns {
            let file = self.column(column.name())?;
            let (index, row) = place(&file)?;
            let block = file.block(index, self.limit)?;
            fill_chain_frame(&mut assembly, &held, (0, row), &block, *column)?;
        }
        Ok(assembly.finish())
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
        let mut places: Vec<Option<usize>> = Vec::new();
        for axis in &self.grid.axes {
            let rows = axis.rows().ok_or(GridError::Grid)?;
            for symbol in symbols {
                let at = rows.iter().position(|row| row.symbol == *symbol);
                places.push(at);
                legs.push(at.map(|at| {
                    let mut futures = [None; MAX_FUTURES];
                    for (slot, (expiry, _)) in rows[at].futures.iter().enumerate() {
                        futures[slot] = Some(*expiry);
                    }
                    futures
                }));
            }
        }
        let assembly = MatrixAssembly::new(identity, symbols, columns, self.frames(), &legs);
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

    fn frames(&self) -> impl Iterator<Item = (u64, u32)> + '_ {
        self.grid
            .captures
            .iter()
            .map(|capture| (capture.timestamp_ms, capture.axis))
    }

    fn each_frame(
        &self,
        field: &str,
        kind: Kind,
        mut visit: impl FnMut(&Block, usize, u32) -> Result<(), ReadError>,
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
                visit(&block, frame, captures[frame].second - start)?;
                frame += 1;
            }
        }
        Ok(())
    }
}

fn kind_of(column: Column) -> Kind {
    if column.is_price() {
        Kind::Price
    } else {
        Kind::Quantity
    }
}

pub struct StoredChainPlan<'a> {
    stored: &'a StoredSource,
    columns: Vec<Column>,
    assembly: DayAssembly,
}

impl StoredChainPlan<'_> {
    pub fn heap_bytes(&self) -> usize {
        self.assembly.heap_bytes()
    }

    pub fn build(self) -> Result<DayColumns, ReadError> {
        let Self {
            stored,
            columns,
            mut assembly,
        } = self;
        let grid = &stored.grid;
        let securities: Vec<Vec<u32>> = grid
            .axes
            .iter()
            .map(|axis| securities_of(grid, axis.ids()))
            .collect::<Result<_, _>>()?;
        let axis_of = |frame: usize| grid.captures[frame].axis as usize;
        assembly.allocate();
        let spot = Column::Price(PriceField::Ltp);
        stored.each_frame(spot.name(), Kind::Price, |block, frame, row| {
            let held = &securities[axis_of(frame)];
            assembly.set_spot(frame, block.price(held[0], row)?);
            assembly.set_vix(frame, block.price(held[1], row)?);
            Ok(())
        })?;
        for column in columns {
            stored.each_frame(column.name(), kind_of(column), |block, frame, row| {
                fill_chain_frame(
                    &mut assembly,
                    &securities[axis_of(frame)],
                    (frame, row),
                    block,
                    column,
                )
            })?;
        }
        Ok(assembly.finish())
    }
}

fn fill_chain_frame(
    assembly: &mut DayAssembly,
    held: &[u32],
    (frame, row): (usize, u32),
    block: &Block,
    column: Column,
) -> Result<(), ReadError> {
    for position in 0..(held.len() - CHAIN_LEADING_IDS) / 2 {
        for (slot, side) in SIDES.into_iter().enumerate() {
            let security = held[CHAIN_LEADING_IDS + 2 * position + slot];
            match column {
                Column::Price(field) => {
                    let price = block.price(security, row)?;
                    assembly.set_price(frame, side, field, position, price);
                }
                Column::Quantity(field) => {
                    let quantity = known(block.quantity(security, row)?, column)?;
                    assembly.set_quantity(frame, side, field, position, quantity);
                }
            }
        }
    }
    Ok(())
}

fn known(quantity: Option<u64>, column: Column) -> Result<u64, ReadError> {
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
        let rows: Vec<Vec<RowSecurities>> = grid
            .axes
            .iter()
            .map(|axis| rows_of(grid, axis))
            .collect::<Result<_, _>>()?;
        assembly.allocate();
        for column in columns {
            stored.each_frame(column.name(), kind_of(column), |block, frame, second| {
                let axis = grid.captures[frame].axis as usize;
                for row in 0..symbols {
                    let Some(at) = places[axis * symbols + row] else {
                        continue;
                    };
                    for leg in Leg::ALL {
                        let Some(security) = rows[axis][at][leg.wire_index()] else {
                            continue;
                        };
                        match column {
                            Column::Price(field) => assembly.set_price(
                                frame,
                                row,
                                leg,
                                field,
                                block.price(security, second)?,
                            ),
                            Column::Quantity(field) => assembly.set_quantity(
                                frame,
                                row,
                                leg,
                                field,
                                known(block.quantity(security, second)?, column)?,
                            ),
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
mod tests;
