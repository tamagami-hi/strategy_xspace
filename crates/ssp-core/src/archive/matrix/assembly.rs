use crate::archive::chain::columns::{Column, PriceField, QuantityField};
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::{LEGS, Leg};
use crate::archive::matrix::day::{FrameRow, MatrixDay, RowLegs};
use crate::archive::matrix::header::MAX_FUTURES;
use crate::archive::matrix::plan::split_columns;
use std::mem::size_of;
use time::Date;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MatrixIdentity {
    pub kind: MatrixKind,
    pub date: Date,
    pub duplicates: u64,
    pub refused_frames: u64,
}

pub type ListedLegs = Option<[Option<Date>; MAX_FUTURES]>;
pub type ListedLots = (Option<u32>, [Option<u32>; MAX_FUTURES]);

#[derive(Debug)]
pub struct MatrixAssembly {
    day: MatrixDay,
}

impl MatrixAssembly {
    pub fn new(
        identity: MatrixIdentity,
        symbols: &[String],
        columns: &[Column],
        frames: impl Iterator<Item = (u64, u32)>,
        rows: &[ListedLegs],
    ) -> Self {
        let (prices, quantities) = split_columns(columns);
        let frames = frames
            .map(|(timestamp_ms, axis)| FrameRow {
                timestamp_ms,
                segment: axis,
            })
            .collect();
        let rows = rows
            .iter()
            .map(|row| RowLegs {
                listed: row.is_some(),
                futures: row.unwrap_or_default(),
                spot_lot: None,
                future_lots: [None; MAX_FUTURES],
            })
            .collect();
        Self {
            day: MatrixDay {
                kind: identity.kind,
                date: identity.date,
                duplicates: identity.duplicates,
                refused_frames: identity.refused_frames,
                symbols: symbols.to_vec(),
                prices,
                quantities,
                frames,
                rows,
                price_cells: Vec::new(),
                quantity_cells: Vec::new(),
                futures_exchange: None,
            },
        }
    }

    pub fn set_lots(&mut self, lots: &[ListedLots]) {
        for (row, (spot_lot, future_lots)) in self.day.rows.iter_mut().zip(lots) {
            row.spot_lot = *spot_lot;
            row.future_lots = *future_lots;
        }
    }

    fn cells(&self) -> usize {
        self.day.frames.len() * self.day.symbols.len() * LEGS
    }

    pub fn heap_bytes(&self) -> usize {
        self.day.heap_bytes()
            + self.cells()
                * (self.day.prices.len() * size_of::<i64>()
                    + self.day.quantities.len() * size_of::<u64>())
    }

    pub fn allocate(&mut self) {
        let cells = self.cells();
        self.day.price_cells = vec![0; cells * self.day.prices.len()];
        self.day.quantity_cells = vec![0; cells * self.day.quantities.len()];
    }

    pub fn set_price(
        &mut self,
        frame: usize,
        row: usize,
        leg: Leg,
        field: PriceField,
        value: Option<i64>,
    ) {
        let column = self
            .day
            .prices
            .iter()
            .position(|held| *held == field)
            .expect("the assembly holds the price column it is given");
        let at = self.day.cell(frame, row, leg) * self.day.prices.len() + column;
        self.day.price_cells[at] = value.unwrap_or(0);
    }

    pub fn set_quantity(
        &mut self,
        frame: usize,
        row: usize,
        leg: Leg,
        field: QuantityField,
        value: u64,
    ) {
        let column = self
            .day
            .quantities
            .iter()
            .position(|held| *held == field)
            .expect("the assembly holds the quantity column it is given");
        let at = self.day.cell(frame, row, leg) * self.day.quantities.len() + column;
        self.day.quantity_cells[at] = value;
    }

    pub fn finish(self) -> MatrixDay {
        self.day
    }
}
