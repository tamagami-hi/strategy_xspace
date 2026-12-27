use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use crate::archive::chain::day::DayColumns;
use crate::archive::chain::frame::ChainFrame;
use std::sync::Arc;

pub const KEPT: [Column; 5] = [
    Column::Price(PriceField::Ltp),
    Column::Price(PriceField::Bid),
    Column::Price(PriceField::Ask),
    Column::Quantity(QuantityField::Volume),
    Column::Quantity(QuantityField::Oi),
];
const MILLIS: u64 = 1_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cell {
    pub last: Option<i64>,
    pub bid: Option<i64>,
    pub ask: Option<i64>,
    pub volume: u64,
    pub oi: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub timestamp_ms: u64,
    pub spot: Option<i64>,
    pub vix: Option<i64>,
    pub strikes: Arc<[i64]>,
    pub calls: Vec<Cell>,
    pub puts: Vec<Cell>,
}

impl Row {
    pub fn of_frame(frame: &ChainFrame<'_>, axis: Option<&Arc<[i64]>>) -> Self {
        let same = axis.filter(|axis| axis.iter().copied().eq(frame.strikes()));
        let side = |side| {
            let places = 0..frame.width();
            places
                .map(|at| Cell {
                    last: frame.price(side, PriceField::Ltp, at),
                    bid: frame.price(side, PriceField::Bid, at),
                    ask: frame.price(side, PriceField::Ask, at),
                    volume: frame.quantity(side, QuantityField::Volume, at),
                    oi: frame.quantity(side, QuantityField::Oi, at),
                })
                .collect()
        };
        Self {
            timestamp_ms: frame.timestamp_ms(),
            spot: frame.spot(),
            vix: frame.vix(),
            strikes: same.map_or_else(|| frame.strikes().collect(), Arc::clone),
            calls: side(Side::Call),
            puts: side(Side::Put),
        }
    }

    pub fn second(&self) -> u64 {
        self.timestamp_ms / MILLIS
    }

    pub fn side(&self, side: Side) -> &[Cell] {
        match side {
            Side::Call => &self.calls,
            Side::Put => &self.puts,
        }
    }

    pub fn cell(&self, side: Side, strike: i64) -> Option<&Cell> {
        let at = self.strikes.binary_search(&strike).ok()?;
        self.side(side).get(at)
    }
}

fn axes_of(rows: &[Row]) -> (Vec<&[i64]>, Vec<(u64, u32)>) {
    let mut axes: Vec<&[i64]> = Vec::new();
    let mut frames = Vec::with_capacity(rows.len());
    for row in rows {
        if axes.last().is_none_or(|axis| **axis != *row.strikes) {
            axes.push(&row.strikes);
        }
        frames.push((row.timestamp_ms, axes.len() as u32 - 1));
    }
    (axes, frames)
}

pub fn columns_of(identity: ChainIdentity, rows: &[Row]) -> DayColumns {
    let (axes, frames) = axes_of(rows);
    let mut day = DayAssembly::new(identity, &KEPT, frames.into_iter(), &axes);
    day.allocate();
    for (frame, row) in rows.iter().enumerate() {
        day.set_spot(frame, row.spot);
        day.set_vix(frame, row.vix);
        for side in [Side::Call, Side::Put] {
            for (at, cell) in row.side(side).iter().enumerate() {
                day.set_price(frame, side, PriceField::Ltp, at, cell.last);
                day.set_price(frame, side, PriceField::Bid, at, cell.bid);
                day.set_price(frame, side, PriceField::Ask, at, cell.ask);
                day.set_quantity(frame, side, QuantityField::Volume, at, cell.volume);
                day.set_quantity(frame, side, QuantityField::Oi, at, cell.oi);
            }
        }
    }
    day.finish()
}
