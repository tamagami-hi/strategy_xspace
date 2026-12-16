use crate::archive::chain::columns::{Column, PriceField, QuantityField};
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::Leg;
use crate::archive::matrix::day::MatrixDay;
use crate::exchange::Exchange;
use crate::instrument::of_day::{future_key, spot_key, stocks_exchange};
use crate::instrument::{InstrumentKey, KeyError};
use time::Date;

#[derive(Debug, Clone, Copy)]
pub struct MatrixSnapshot<'v> {
    day: &'v MatrixDay,
    frame: usize,
    now: u64,
}

impl<'v> MatrixSnapshot<'v> {
    pub(crate) fn new(day: &'v MatrixDay, frame: usize, now: u64) -> Self {
        Self { day, frame, now }
    }

    pub fn kind(&self) -> MatrixKind {
        self.day.kind()
    }

    pub fn futures_exchange(&self, symbol: &str) -> Exchange {
        self.day
            .futures_exchange()
            .unwrap_or_else(|| stocks_exchange(symbol))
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

    pub fn lot_size(&self, row: usize, leg: Leg) -> Option<u32> {
        self.day.lot_size(self.frame, row, leg)
    }

    pub fn key(&self, row: usize, leg: Leg) -> Option<Result<InstrumentKey, KeyError>> {
        if !self.has_leg(row, leg) {
            return None;
        }
        let symbol = &self.day.symbols()[row];
        let kind = self.day.kind();
        Some(match leg.future_slot() {
            None => spot_key(symbol, kind),
            Some(_) => future_key(
                symbol,
                self.expiry(row, leg)?,
                kind,
                self.day.futures_exchange(),
            ),
        })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/view/matrix.rs"]
mod tests;
