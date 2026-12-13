use crate::replay::book::{Instrument, side_name};
use crate::replay::book_view::instrument_view;
use crate::replay::grid::MILLIS;
use crate::replay::refusal::Refusal;
use serde_json::{Value, json};
use ssp_core::results::fills::Side;

const MOST_KEPT: usize = u16::MAX as usize;

pub struct RefusedOrder {
    pub second: u64,
    pub instrument: Instrument,
    pub side: Side,
    pub lots: i64,
    pub refusal: Refusal,
}

#[derive(Default)]
pub struct RefusedOrders {
    orders: Vec<RefusedOrder>,
}

impl RefusedOrders {
    pub fn keep(&mut self, order: RefusedOrder) {
        if self.orders.len() == MOST_KEPT {
            self.orders.remove(0);
        }
        self.orders.push(order);
    }

    pub fn view(&self) -> Value {
        let orders = self.orders.iter().map(|order| {
            json!({
                "ts": order.second * MILLIS,
                "instrument": instrument_view(&order.instrument),
                "side": side_name(order.side),
                "lots": order.lots,
                "code": order.refusal.code(),
                "words": order.refusal.words(),
            })
        });
        Value::Array(orders.collect())
    }
}
