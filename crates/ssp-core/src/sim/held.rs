use super::book::Sim;
use super::order::Pending;
use super::record::{Filled, Position};
use crate::costs::charges::{Trade, charge};
use crate::costs::units::NANO;
use crate::tables::InstrumentKind;

impl Sim<'_> {
    fn entry_waits(&self, position: &Position) -> bool {
        position.instrument.kind() == InstrumentKind::EquityDelivery
            && position.entry.date == self.context.date
    }

    pub(super) fn closes_on_entry_day(&self, waiting: &Pending, filled: Filled) -> bool {
        !waiting.opens
            && !filled.unfilled_at_close
            && self
                .position(waiting.order.leg)
                .is_some_and(|position| self.entry_waits(position))
    }

    pub(super) fn book_entry(&mut self, index: usize, kind: InstrumentKind) {
        if !self.entry_waits(&self.open[index]) {
            return;
        }
        let exchange = self.open[index]
            .instrument
            .charged_on(self.context.exchange);
        let entry = &self.open[index].entry;
        let fill_id = entry.fill_id;
        let charged = charge(
            &self.context.tables,
            &Trade {
                date: entry.date,
                exchange,
                kind,
                side: entry.side,
                price_nano: i128::from(entry.fill_price) * NANO,
                quantity: entry.quantity,
            },
        );
        self.open[index].entry.charges = charged.components;
        if let Some(fill) = self.fills.iter_mut().find(|fill| fill.fill_id == fill_id) {
            fill.charges = charged.components;
        }
        self.book_charge((exchange, kind), Some(&charged), "unfilled_at_close");
    }

    pub(super) fn book_held_entries(&mut self) {
        for index in 0..self.open.len() {
            self.book_entry(index, InstrumentKind::EquityDelivery);
        }
    }
}
