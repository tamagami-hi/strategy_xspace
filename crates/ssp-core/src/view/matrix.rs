use crate::archive::chain::columns::{Column, PriceField, QuantityField};
use crate::archive::layout::{MatrixKind, Underlying};
use crate::archive::matrix::columns::Leg;
use crate::archive::matrix::day::MatrixDay;
use crate::exchange::Exchange;
use crate::registry::key::{Index, Key};
use crate::registry::table::Registry;
use time::Date;

#[derive(Debug, Clone, Copy)]
pub struct MatrixSnapshot<'v> {
    day: &'v MatrixDay,
    ids: &'v Registry,
    frame: usize,
    now: u64,
}

impl<'v> MatrixSnapshot<'v> {
    pub(crate) fn new(day: &'v MatrixDay, ids: &'v Registry, frame: usize, now: u64) -> Self {
        Self {
            day,
            ids,
            frame,
            now,
        }
    }

    pub fn kind(&self) -> MatrixKind {
        self.day.kind()
    }

    pub fn futures_exchange(&self, symbol: &str) -> Exchange {
        self.day
            .futures_exchange()
            .unwrap_or_else(|| Key::stocks_exchange(symbol))
    }

    pub fn timestamp_ms(&self) -> u64 {
        self.day.timestamp_ms(self.frame)
    }

    pub fn second(&self) -> u64 {
        self.day.second(self.frame)
    }

    pub fn age(&self) -> u64 {
        self.now - self.second()
    }

    pub fn row_of(&self, symbol: &str) -> Option<usize> {
        self.day.row_of(symbol)
    }

    pub fn has_leg(&self, row: usize, leg: Leg) -> bool {
        self.day.has_leg(self.frame, row, leg)
    }

    pub fn expiry(&self, row: usize, leg: Leg) -> Option<Date> {
        self.day.expiry(self.frame, row, leg)
    }

    pub fn leg_of(&self, row: usize, expiry: Date) -> Option<Leg> {
        Leg::ALL
            .into_iter()
            .find(|leg| self.expiry(row, *leg) == Some(expiry))
    }

    pub fn price(&self, row: usize, leg: Leg, field: PriceField) -> Option<i64> {
        self.day.price(self.frame, row, leg, field)
    }

    pub fn quantity(&self, row: usize, leg: Leg, field: QuantityField) -> Option<u64> {
        self.day.quantity(self.frame, row, leg, field)
    }

    pub fn traded_price(&self, row: usize, leg: Leg, field: PriceField) -> Option<i64> {
        let index_spot = self.kind() == MatrixKind::IndexFno && leg == Leg::Spot;
        let volume = self.held_quantity(row, leg, QuantityField::Volume);
        let untraded = field == PriceField::Ltp && !index_spot && volume == Some(0);
        self.price(row, leg, field).filter(|_| !untraded)
    }

    pub fn held_quantity(&self, row: usize, leg: Leg, field: QuantityField) -> Option<u64> {
        self.day
            .holds(Column::Quantity(field))
            .then(|| self.quantity(row, leg, field))
            .flatten()
    }

    pub fn security_id(&self, row: usize, leg: Leg) -> Option<u32> {
        if !self.has_leg(row, leg) {
            return None;
        }
        let symbol = &self.day.symbols()[row];
        let expiry = self.expiry(row, leg);
        let key = match self.day.kind() {
            MatrixKind::IndexFno => {
                let index = Index::classified(Underlying::from_name(symbol)?)?;
                match expiry {
                    None => Key::IndexSpot(index),
                    Some(expiry) => Key::IndexFuture { index, expiry },
                }
            }
            MatrixKind::Stocks => {
                let symbol = symbol.clone();
                match (expiry, self.day.futures_exchange()) {
                    (None, _) => Key::Stock { symbol },
                    (Some(expiry), Some(exchange)) => Key::StockFuture {
                        symbol,
                        expiry,
                        exchange,
                    },
                    (Some(expiry), None) => Key::stock_future(symbol, expiry),
                }
            }
        };
        self.ids.id(&key)
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/view/matrix.rs"]
mod tests;
