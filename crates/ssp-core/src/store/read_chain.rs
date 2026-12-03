use super::block::{Block, Kind};
use super::column::ColumnFile;
use super::grid::GridError;
use super::read::{ReadError, StoredSource, Strip, kind_of, known, sorted};
use super::transcode::securities_of;
use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{Column, PriceField, Side};
use crate::archive::chain::day::DayColumns;
use crate::registry::register::underlying_of;
use std::fs::File;
use std::ops::{ControlFlow, Range};

const CHAIN_LEADING_IDS: usize = 2;
const SIDES: [Side; 2] = [Side::Call, Side::Put];

impl StoredSource {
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
        let mut found = None;
        self.walk_chain(capture..capture + 1, columns, &mut |day| {
            found = Some(day);
            ControlFlow::Break(())
        })?;
        found.ok_or(ReadError::Empty)
    }

    pub fn walk_chain(
        &self,
        captures: Range<usize>,
        columns: &[Column],
        visit: &mut dyn FnMut(DayColumns) -> ControlFlow<()>,
    ) -> Result<(), ReadError> {
        let underlying =
            underlying_of(&self.source).ok_or_else(|| ReadError::Source(self.source.clone()))?;
        let mut spots = self.held(Column::Price(PriceField::Ltp))?;
        let mut held: Vec<HeldColumn> = columns
            .iter()
            .map(|column| self.held(*column))
            .collect::<Result<_, _>>()?;
        for capture in captures {
            let at = self.grid.captures.get(capture).ok_or(ReadError::Empty)?;
            let axis = self
                .grid
                .axes
                .get(at.axis as usize)
                .ok_or(GridError::Grid)?;
            let identity = ChainIdentity {
                underlying,
                date: self.grid.date(),
                expiry_date: axis.expiry().ok_or(GridError::Grid)?,
                axis_untrusted: self.grid.axis_untrusted(),
                duplicates: self.grid.duplicates(),
                refused_frames: self.grid.refused_frames(),
            };
            let strikes = axis.strikes().ok_or(GridError::Grid)?;
            let frames = std::iter::once((at.timestamp_ms, 0));
            let mut assembly = DayAssembly::new(identity, columns, frames, &[strikes]);
            assembly.allocate();
            let securities = securities_of(&self.grid, axis.ids())?;
            let (block, row) = spots.at(at.second, self.limit)?;
            assembly.set_spot(0, block.price(securities[0], row)?);
            assembly.set_vix(0, block.price(securities[1], row)?);
            for one in &mut held {
                let column = one.column;
                let (block, row) = one.at(at.second, self.limit)?;
                fill_chain_frame(&mut assembly, &securities, (0, row), block, column)?;
            }
            if visit(assembly.finish()).is_break() {
                break;
            }
        }
        Ok(())
    }

    fn held(&self, column: Column) -> Result<HeldColumn, ReadError> {
        Ok(HeldColumn {
            column,
            file: self.column(column.name())?,
            block: None,
        })
    }
}

struct HeldColumn {
    column: Column,
    file: ColumnFile<File>,
    block: Option<(u32, Block)>,
}

impl HeldColumn {
    fn at(&mut self, second: u32, limit: usize) -> Result<(&Block, u32), ReadError> {
        let (index, row) = self
            .file
            .place(second)
            .ok_or_else(|| ReadError::Column(self.column.name().to_string()))?;
        if self.block.as_ref().is_none_or(|(held, _)| *held != index) {
            self.block = Some((index, self.file.block(index, limit)?));
        }
        let (_, block) = self.block.as_ref().ok_or(ReadError::Empty)?;
        Ok((block, row))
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
        assembly.allocate();
        let spot = Column::Price(PriceField::Ltp);
        let index = lanes_of(&securities, true, columns.contains(&spot));
        stored.each_strip(spot.name(), Kind::Price, &index, |strip| {
            put(&mut assembly, &strip, spot)
        })?;
        let legs = lanes_of(&securities, false, true);
        for column in columns.into_iter().filter(|column| *column != spot) {
            stored.each_strip(column.name(), kind_of(column), &legs, |strip| {
                put(&mut assembly, &strip, column)
            })?;
        }
        Ok(assembly.finish())
    }
}

#[derive(Debug, Clone, Copy)]
enum Slot {
    Spot,
    Vix,
    Leg(usize, Side),
}

fn lanes_of(securities: &[Vec<u32>], index: bool, legs: bool) -> Vec<Vec<(u32, Slot)>> {
    securities
        .iter()
        .map(|held| {
            let mut lanes = Vec::with_capacity(held.len());
            if index {
                lanes.extend([(held[0], Slot::Spot), (held[1], Slot::Vix)]);
            }
            if legs {
                lanes.extend(leg_lanes(held));
            }
            sorted(lanes)
        })
        .collect()
}

fn leg_lanes(held: &[u32]) -> impl Iterator<Item = (u32, Slot)> + '_ {
    (0..(held.len() - CHAIN_LEADING_IDS) / 2).flat_map(move |position| {
        SIDES.into_iter().enumerate().map(move |(slot, side)| {
            let security = held[CHAIN_LEADING_IDS + 2 * position + slot];
            (security, Slot::Leg(position, side))
        })
    })
}

fn put(
    assembly: &mut DayAssembly,
    strip: &Strip<'_, Slot>,
    column: Column,
) -> Result<(), ReadError> {
    let frames = strip.frames.clone();
    match (strip.target, column) {
        (Slot::Spot, _) => {
            for frame in frames {
                assembly.set_spot(frame, strip.price(frame));
            }
        }
        (Slot::Vix, _) => {
            for frame in frames {
                assembly.set_vix(frame, strip.price(frame));
            }
        }
        (Slot::Leg(position, side), Column::Price(field)) => {
            assembly.fill_prices((field, side, position), frames, |frame| strip.price(frame));
        }
        (Slot::Leg(position, side), Column::Quantity(field)) => {
            let mut unknown = false;
            assembly.fill_quantities((field, side, position), frames, |frame| {
                let quantity = strip.quantity(frame);
                unknown |= quantity.is_none();
                quantity.unwrap_or(0)
            });
            if unknown {
                return Err(ReadError::Quantity(column.name().to_string()));
            }
        }
    }
    Ok(())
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

#[cfg(test)]
#[path = "../../../../tests/unit/core/store/read_chain.rs"]
mod tests;
