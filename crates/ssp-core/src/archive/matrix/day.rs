use crate::archive::chain::columns::{Column, PriceField, QuantityField};
use crate::archive::error::DayError;
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::{LEGS, Leg};
use crate::archive::matrix::header::MAX_FUTURES;
use crate::archive::matrix::once::open_matrix_day;
use crate::archive::matrix::plan::matrix_files_of_day;
use crate::exchange::Exchange;
use std::mem::size_of;
use std::path::Path;
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FrameRow {
    pub(super) timestamp_ms: u64,
    pub(super) segment: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct RowLegs {
    pub(super) listed: bool,
    pub(super) futures: [Option<Date>; MAX_FUTURES],
    pub(super) spot_lot: Option<u32>,
    pub(super) future_lots: [Option<u32>; MAX_FUTURES],
}

#[derive(Debug, PartialEq)]
pub struct MatrixDay {
    pub(super) kind: MatrixKind,
    pub(super) date: Date,
    pub(super) duplicates: u64,
    pub(super) refused_frames: u64,
    pub(super) symbols: Vec<String>,
    pub(super) prices: Vec<PriceField>,
    pub(super) quantities: Vec<QuantityField>,
    pub(super) frames: Vec<FrameRow>,
    pub(super) rows: Vec<RowLegs>,
    pub(super) price_cells: Vec<i64>,
    pub(super) quantity_cells: Vec<u64>,
    pub(super) futures_exchange: Option<Exchange>,
}

impl MatrixDay {
    pub fn open(
        root: &Path,
        kind: MatrixKind,
        date: Date,
        symbols: &[String],
        columns: &[Column],
    ) -> Result<Self, DayError> {
        let files = matrix_files_of_day(root, kind, date)?;
        open_matrix_day(files, symbols, columns, usize::MAX)?.build()
    }

    pub fn kind(&self) -> MatrixKind {
        self.kind
    }

    pub fn futures_exchange(&self) -> Option<Exchange> {
        self.futures_exchange
    }

    pub fn with_futures_exchange(self, exchange: Exchange) -> Self {
        Self {
            futures_exchange: Some(exchange),
            ..self
        }
    }

    pub fn date(&self) -> Date {
        self.date
    }

    pub fn duplicates(&self) -> u64 {
        self.duplicates
    }

    pub fn refused_frames(&self) -> u64 {
        self.refused_frames
    }

    pub fn symbols(&self) -> &[String] {
        &self.symbols
    }

    pub fn row_of(&self, symbol: &str) -> Option<usize> {
        self.symbols.iter().position(|asked| asked == symbol)
    }

    pub fn listed(&self, row: usize) -> bool {
        (0..self.frames.len()).any(|frame| self.legs(frame, row).listed)
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn holds(&self, column: Column) -> bool {
        match column {
            Column::Price(field) => self.prices.contains(&field),
            Column::Quantity(field) => self.quantities.contains(&field),
        }
    }

    pub fn timestamp_ms(&self, frame: usize) -> u64 {
        self.frames[frame].timestamp_ms
    }

    pub fn second(&self, frame: usize) -> u64 {
        self.timestamp_ms(frame) / 1000
    }

    pub fn has_leg(&self, frame: usize, row: usize, leg: Leg) -> bool {
        let legs = self.legs(frame, row);
        legs.listed
            && leg
                .future_slot()
                .is_none_or(|slot| legs.futures[slot].is_some())
    }

    pub fn expiry(&self, frame: usize, row: usize, leg: Leg) -> Option<Date> {
        self.legs(frame, row).futures[leg.future_slot()?]
    }

    pub fn lot_size(&self, frame: usize, row: usize, leg: Leg) -> Option<u32> {
        let legs = self.legs(frame, row);
        match leg.future_slot() {
            None => legs.spot_lot,
            Some(slot) => legs.future_lots[slot],
        }
        .filter(|_| self.has_leg(frame, row, leg))
    }

    pub fn price(&self, frame: usize, row: usize, leg: Leg, field: PriceField) -> Option<i64> {
        let column = self
            .prices
            .iter()
            .position(|held| *held == field)
            .expect("the day holds the price column it is asked for");
        let at = self.cell(frame, row, leg) * self.prices.len() + column;
        let value = self.price_cells[at];
        (self.has_leg(frame, row, leg) && value != 0).then_some(value)
    }

    pub fn quantity(
        &self,
        frame: usize,
        row: usize,
        leg: Leg,
        field: QuantityField,
    ) -> Option<u64> {
        let column = self
            .quantities
            .iter()
            .position(|held| *held == field)
            .expect("the day holds the quantity column it is asked for");
        let at = self.cell(frame, row, leg) * self.quantities.len() + column;
        self.has_leg(frame, row, leg)
            .then_some(self.quantity_cells[at])
    }

    pub fn at_second(&self, second: u64) -> Option<usize> {
        self.frames
            .binary_search_by_key(&second, |row| row.timestamp_ms / 1000)
            .ok()
    }

    pub fn first_from(&self, second: u64) -> usize {
        self.frames
            .partition_point(|row| row.timestamp_ms / 1000 < second)
    }

    pub fn at_or_before(&self, second: u64) -> Option<usize> {
        self.first_from(second + 1).checked_sub(1)
    }

    pub fn heap_bytes(&self) -> usize {
        self.symbols.capacity() * size_of::<String>()
            + self.symbols.iter().map(String::capacity).sum::<usize>()
            + self.prices.capacity() * size_of::<PriceField>()
            + self.quantities.capacity() * size_of::<QuantityField>()
            + self.frames.capacity() * size_of::<FrameRow>()
            + self.rows.capacity() * size_of::<RowLegs>()
            + self.price_cells.capacity() * size_of::<i64>()
            + self.quantity_cells.capacity() * size_of::<u64>()
    }

    pub(super) fn cell(&self, frame: usize, row: usize, leg: Leg) -> usize {
        (frame * self.symbols.len() + self.inside(row)) * LEGS + leg.wire_index()
    }

    fn legs(&self, frame: usize, row: usize) -> RowLegs {
        let segment = self.frames[frame].segment as usize;
        self.rows[segment * self.symbols.len() + self.inside(row)]
    }

    fn inside(&self, row: usize) -> usize {
        assert!(
            row < self.symbols.len(),
            "row {row} is outside the {} rows the day was opened with",
            self.symbols.len()
        );
        row
    }
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/matrix/day.rs"]
mod tests;
