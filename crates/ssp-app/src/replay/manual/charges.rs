use super::Manual;
use crate::replay::book_charges::{BookCharges, ChargeMarket, charges_of, charges_view};
use serde_json::Value;

impl Manual<'_> {
    pub fn charges_at(&self, second: u64) -> Option<BookCharges> {
        let charging = self.charging.as_ref()?;
        let rows = &self.rows;
        let market = ChargeMarket {
            date: rows.date,
            underlying: &rows.underlying,
            exchange: rows.exchange,
            charges: &rows.charges,
        };
        let book = self.book_at(second);
        let kind_of = |instrument: &_| self.kind_of(instrument).ok();
        Some(charges_of(&book, &market, charging, kind_of))
    }

    pub(super) fn charges_view(&self, second: u64, total: Option<i64>) -> Value {
        match (&self.charging, self.charges_at(second)) {
            (Some(charging), Some(charges)) => charges_view(charging, &charges, total),
            _ => Value::Null,
        }
    }
}
