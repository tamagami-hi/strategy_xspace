use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::assembly::{MatrixAssembly, MatrixIdentity};
use crate::archive::matrix::columns::Leg;
use crate::archive::matrix::day::MatrixDay;
use crate::archive::matrix::header::MAX_FUTURES;
use crate::candles::frame::Cell;
use crate::candles::path::{POINTS, PathOrder, price_at};
use crate::candles::path_day::FrameGrid;
use crate::exchange::Exchange;
use std::collections::{BTreeMap, BTreeSet};
use time::Date;

pub const STOCK_COLUMNS: [Column; 5] = [
    Column::Price(PriceField::Ltp),
    Column::Price(PriceField::Bid),
    Column::Price(PriceField::Ask),
    Column::Quantity(QuantityField::BidQty),
    Column::Quantity(QuantityField::AskQty),
];
const FUTURE_LEGS: [Leg; MAX_FUTURES] = [Leg::FutCurrent, Leg::FutMid, Leg::FutFar];

pub type Minutes = BTreeMap<u64, Cell>;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct StockMinutes {
    pub equity: Option<Minutes>,
    pub futures: Vec<(Date, Minutes)>,
    pub futures_exchange: Option<Exchange>,
}

impl StockMinutes {
    pub fn starts(&self) -> BTreeSet<u64> {
        let futures = self.futures.iter().flat_map(|(_, minutes)| minutes.keys());
        self.equity
            .iter()
            .flat_map(Minutes::keys)
            .chain(futures)
            .copied()
            .collect()
    }

    pub fn guide(&self, start: u64) -> Cell {
        let held = |minutes: &Minutes| minutes.get(&start).copied().filter(Cell::exists);
        let equity = self.equity.as_ref().and_then(held);
        let nearest = || self.futures.iter().find_map(|(_, minutes)| held(minutes));
        equity.or_else(nearest).unwrap_or_default()
    }
}

pub fn walked_matrix(
    date: Date,
    symbol: &str,
    minutes: &StockMinutes,
    order: PathOrder,
    grid: FrameGrid,
) -> MatrixDay {
    let identity = MatrixIdentity {
        kind: MatrixKind::Stocks,
        date,
        duplicates: 0,
        refused_frames: 0,
    };
    let starts: Vec<u64> = minutes.starts().into_iter().collect();
    let stamps = starts
        .iter()
        .flat_map(|start| grid.stamps(*start))
        .map(|stamp| (stamp, 0));
    let mut listed = [None; MAX_FUTURES];
    for (slot, (expiry, _)) in minutes.futures.iter().take(MAX_FUTURES).enumerate() {
        listed[slot] = Some(*expiry);
    }
    let symbols = [symbol.to_string()];
    let mut assembly =
        MatrixAssembly::new(identity, &symbols, &STOCK_COLUMNS, stamps, &[Some(listed)]);
    assembly.allocate();
    let held = minutes.equity.iter().map(|equity| (Leg::Spot, equity));
    let futures = FUTURE_LEGS.iter().copied().zip(minutes.futures.iter());
    let legs: Vec<(Leg, &Minutes)> = held
        .chain(futures.map(|(leg, (_, minutes))| (leg, minutes)))
        .collect();
    for (minute, start) in starts.iter().enumerate() {
        let walk = order.walk(&minutes.guide(*start));
        for (leg, candles) in &legs {
            let Some(cell) = candles.get(start) else {
                continue;
            };
            for (point, step) in walk.iter().enumerate() {
                let price = price_at(cell, *step, Side::Call);
                let frame = minute * POINTS + point;
                assembly.set_price(frame, 0, *leg, PriceField::Ltp, price);
            }
        }
    }
    let day = assembly.finish();
    match minutes.futures_exchange {
        Some(exchange) => day.with_futures_exchange(exchange),
        None => day,
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/candles/stock_matrix.rs"]
mod tests;
