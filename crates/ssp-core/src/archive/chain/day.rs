use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use crate::archive::chain::plan::plan_day;
use crate::archive::error::DayError;
use crate::archive::layout::{Underlying, chain_day_files};
use std::mem::size_of;
use std::path::Path;
use time::Date;

pub(super) const SIDES: [Side; 2] = [Side::Call, Side::Put];
pub(super) const PRICE_SLOTS: usize = 2 * PriceField::ALL.len();
pub(super) const QUANTITY_SLOTS: usize = 2 * QuantityField::ALL.len();
pub(super) const WIDE_PRICE: i32 = i32::MIN;
pub(super) const WIDE_QUANTITY: u32 = u32::MAX;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct FrameRow {
    pub(super) timestamp_ms: u64,
    pub(super) spot: i64,
    pub(super) vix: i64,
    pub(super) axis: u32,
    pub(super) first_cell: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct AxisRow {
    pub(super) first_strike: u32,
    pub(super) width: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Wide<T> {
    pub(super) cell: u32,
    pub(super) value: T,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Layout {
    pub(super) cells: usize,
    pub(super) price_slots: [Option<u8>; PRICE_SLOTS],
    pub(super) quantity_slots: [Option<u8>; QUANTITY_SLOTS],
    pub(super) price_columns: usize,
    pub(super) quantity_columns: usize,
}

#[derive(Debug)]
pub struct DayColumns {
    pub(super) underlying: Underlying,
    pub(super) date: Date,
    pub(super) expiry_date: Date,
    pub(super) axis_untrusted: bool,
    pub(super) duplicates: u64,
    pub(super) refused_frames: u64,
    pub(super) layout: Layout,
    pub(super) frames: Vec<FrameRow>,
    pub(super) axes: Vec<AxisRow>,
    pub(super) strikes: Vec<i64>,
    pub(super) prices: Vec<i32>,
    pub(super) quantities: Vec<u32>,
    pub(super) wide_prices: Vec<Wide<i64>>,
    pub(super) wide_quantities: Vec<Wide<u64>>,
}

impl DayColumns {
    pub fn open(
        root: &Path,
        underlying: Underlying,
        date: Date,
        columns: &[Column],
    ) -> Result<Self, DayError> {
        let files = chain_day_files(root, underlying, date)
            .map_err(|error| DayError::Listing(error.to_string()))?
            .ok_or_else(|| DayError::Missing {
                underlying: underlying.name().to_string(),
                date,
            })?;
        plan_day(files, columns)?.build()
    }

    pub fn underlying(&self) -> Underlying {
        self.underlying
    }

    pub fn date(&self) -> Date {
        self.date
    }

    pub fn expiry_date(&self) -> Date {
        self.expiry_date
    }

    pub fn axis_untrusted(&self) -> bool {
        self.axis_untrusted
    }

    pub fn duplicates(&self) -> u64 {
        self.duplicates
    }

    pub fn refused_frames(&self) -> u64 {
        self.refused_frames
    }

    pub fn len(&self) -> usize {
        self.frames.len()
    }

    pub fn is_empty(&self) -> bool {
        self.frames.is_empty()
    }

    pub fn timestamp_ms(&self, frame: usize) -> u64 {
        self.frames[frame].timestamp_ms
    }

    pub fn second(&self, frame: usize) -> u64 {
        self.timestamp_ms(frame) / 1000
    }

    pub fn spot(&self, frame: usize) -> Option<i64> {
        known(self.frames[frame].spot)
    }

    pub fn vix(&self, frame: usize) -> Option<i64> {
        known(self.frames[frame].vix)
    }

    pub fn strikes(&self, frame: usize) -> &[i64] {
        let axis = self.axes[self.frames[frame].axis as usize];
        let first = axis.first_strike as usize;
        &self.strikes[first..first + axis.width as usize]
    }

    pub fn width(&self, frame: usize) -> usize {
        self.strikes(frame).len()
    }

    pub fn holds(&self, column: Column) -> bool {
        SIDES.iter().all(|side| match column {
            Column::Price(field) => self.layout.price_slots[price_slot(field, *side)].is_some(),
            Column::Quantity(field) => {
                self.layout.quantity_slots[quantity_slot(field, *side)].is_some()
            }
        })
    }

    pub fn price(
        &self,
        frame: usize,
        side: Side,
        field: PriceField,
        position: usize,
    ) -> Option<i64> {
        let column = self.layout.price_slots[price_slot(field, side)]
            .expect("the day holds the price column it is asked for");
        let at = self.cell(usize::from(column), frame, position);
        let value = match self.prices[at] {
            WIDE_PRICE => wide(&self.wide_prices, at),
            narrow => i64::from(narrow),
        };
        known(value)
    }

    pub fn quantity(&self, frame: usize, side: Side, field: QuantityField, position: usize) -> u64 {
        let column = self.layout.quantity_slots[quantity_slot(field, side)]
            .expect("the day holds the quantity column it is asked for");
        let at = self.cell(usize::from(column), frame, position);
        match self.quantities[at] {
            WIDE_QUANTITY => wide(&self.wide_quantities, at),
            narrow => u64::from(narrow),
        }
    }

    pub fn at_second(&self, second: u64) -> Option<usize> {
        self.frames
            .binary_search_by_key(&second, |row| row.timestamp_ms / 1000)
            .ok()
    }

    pub fn at_or_before(&self, second: u64) -> Option<usize> {
        let after = self
            .frames
            .partition_point(|row| row.timestamp_ms / 1000 <= second);
        after.checked_sub(1)
    }

    pub fn heap_bytes(&self) -> usize {
        self.frames.capacity() * size_of::<FrameRow>()
            + self.axes.capacity() * size_of::<AxisRow>()
            + self.strikes.capacity() * size_of::<i64>()
            + self.prices.capacity() * size_of::<i32>()
            + self.quantities.capacity() * size_of::<u32>()
            + self.wide_prices.capacity() * size_of::<Wide<i64>>()
            + self.wide_quantities.capacity() * size_of::<Wide<u64>>()
    }

    fn cell(&self, column: usize, frame: usize, position: usize) -> usize {
        let width = self.width(frame);
        assert!(
            position < width,
            "position {position} is outside a frame of width {width}"
        );
        column * self.layout.cells + self.frames[frame].first_cell as usize + position
    }
}

fn wide<T: Copy>(table: &[Wide<T>], at: usize) -> T {
    let found = table
        .binary_search_by_key(&(at as u32), |wide| wide.cell)
        .expect("a cell marked wide has its value in the wide table");
    table[found].value
}

pub(super) fn price_slot(field: PriceField, side: Side) -> usize {
    2 * field as usize + side as usize
}

pub(super) fn quantity_slot(field: QuantityField, side: Side) -> usize {
    2 * field as usize + side as usize
}

fn known(value: i64) -> Option<i64> {
    (value != 0).then_some(value)
}

#[cfg(test)]
#[path = "../../../../../tests/unit/core/archive/chain/day.rs"]
mod tests;
