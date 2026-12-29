use crate::archive::chain::assembly::{ChainIdentity, DayAssembly};
use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use crate::archive::chain::day::DayColumns;
use crate::archive::chain::frame::ChainFrame;
use crate::whatif::played::{Closes, rupees};
use std::sync::Arc;

pub const KEPT: [Column; 2] = [
    Column::Price(PriceField::Ltp),
    Column::Quantity(QuantityField::Volume),
];
const MILLIS: u64 = 1_000;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Cell {
    pub last: Option<i64>,
    pub volume: u64,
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

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Newest {
    pub second: u64,
    pub closes: Closes,
}

impl Cell {
    pub fn traded(&self) -> Option<i64> {
        self.last.filter(|_| self.volume > 0)
    }
}

impl Row {
    pub fn newest(&self) -> Newest {
        Newest {
            second: self.second(),
            closes: Closes {
                index: rupees(self.spot),
                vix: rupees(self.vix),
            },
        }
    }

    pub fn of_frame(frame: &ChainFrame<'_>, axis: Option<&Arc<[i64]>>) -> Self {
        let same = axis.filter(|axis| axis.iter().copied().eq(frame.strikes()));
        let side = |side| {
            let places = 0..frame.width();
            places
                .map(|at| Cell {
                    last: frame.price(side, PriceField::Ltp, at),
                    volume: frame.quantity(side, QuantityField::Volume, at),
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

    pub fn of_columns(day: &DayColumns, frame: usize, axis: Option<&Arc<[i64]>>) -> Self {
        let strikes = day.strikes(frame);
        let same = axis.filter(|axis| axis.as_ref() == strikes);
        let side = |side| {
            let places = 0..strikes.len();
            places
                .map(|at| Cell {
                    last: day.price(frame, side, PriceField::Ltp, at),
                    volume: day.quantity(frame, side, QuantityField::Volume, at),
                })
                .collect()
        };
        Self {
            timestamp_ms: day.timestamp_ms(frame),
            spot: day.spot(frame),
            vix: day.vix(frame),
            strikes: same.map_or_else(|| strikes.into(), Arc::clone),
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
                day.set_quantity(frame, side, QuantityField::Volume, at, cell.volume);
            }
        }
    }
    day.finish()
}
