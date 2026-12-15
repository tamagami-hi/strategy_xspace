use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::assembly::{MatrixAssembly, MatrixIdentity};
use crate::archive::matrix::columns::Leg;
use crate::archive::matrix::day::MatrixDay;
use crate::archive::matrix::header::MAX_FUTURES;
use crate::candles::frame::Cell;
use crate::candles::path::{POINTS, PathOrder, Point, price_at};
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
pub const ADVERSE_STOCK_COLUMNS: [Column; 7] = [
    Column::Price(PriceField::Ltp),
    Column::Price(PriceField::Bid),
    Column::Price(PriceField::Ask),
    Column::Quantity(QuantityField::BidQty),
    Column::Quantity(QuantityField::AskQty),
    Column::Price(PriceField::OhlcHigh),
    Column::Price(PriceField::OhlcLow),
];
const EXTREMES: [usize; 2] = [1, 2];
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
    let columns: &[Column] = match order.is_adverse() {
        true => &ADVERSE_STOCK_COLUMNS,
        false => &STOCK_COLUMNS,
    };
    let mut assembly = MatrixAssembly::new(identity, &symbols, columns, stamps, &[Some(listed)]);
    assembly.allocate();
    let held = minutes.equity.iter().map(|equity| (Leg::Spot, equity));
    let futures = FUTURE_LEGS.iter().copied().zip(minutes.futures.iter());
    let legs: Vec<(Leg, &Minutes)> = held
        .chain(futures.map(|(leg, (_, minutes))| (leg, minutes)))
        .collect();
    for (minute, start) in starts.iter().enumerate() {
        let walk = order.walk();
        for (leg, candles) in &legs {
            let Some(cell) = candles.get(start) else {
                continue;
            };
            for (point, step) in walk.iter().enumerate() {
                let price = price_at(cell, *step, Side::Call);
                let frame = minute * POINTS + point;
                assembly.set_price(frame, 0, *leg, PriceField::Ltp, price);
                if order.is_adverse() && EXTREMES.contains(&point) {
                    for extreme in [Point::High, Point::Low] {
                        let own = extreme.price(cell);
                        assembly.set_price(frame, 0, *leg, extreme.held_field(), own);
                    }
                }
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
