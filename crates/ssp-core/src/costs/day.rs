use super::charges::Charged;
use super::units::{E27, ceil_div};
use crate::exchange::Exchange;
use crate::tables::{InstrumentKind, Segment};
use std::collections::BTreeMap;

pub fn segment_of(kind: InstrumentKind) -> Segment {
    match kind {
        InstrumentKind::IndexOption | InstrumentKind::IndexFuture | InstrumentKind::StockFuture => {
            Segment::Fo
        }
        InstrumentKind::Equity
        | InstrumentKind::EquityIntraday
        | InstrumentKind::EquityDelivery => Segment::Cm,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DayCharges {
    segments: BTreeMap<(Exchange, Segment), Option<i128>>,
}

impl DayCharges {
    pub fn add(&mut self, exchange: Exchange, kind: InstrumentKind, charged: &Charged) {
        let total = self
            .segments
            .entry((exchange, segment_of(kind)))
            .or_insert(Some(0));
        *total = total
            .zip(charged.exact_e27)
            .and_then(|(sum, part)| sum.checked_add(part));
    }

    pub fn add_unknown(&mut self, exchange: Exchange, kind: InstrumentKind) {
        self.segments.insert((exchange, segment_of(kind)), None);
    }

    pub fn segment_paise(&self, exchange: Exchange, segment: Segment) -> Option<i64> {
        let exact = self
            .segments
            .get(&(exchange, segment))
            .copied()
            .unwrap_or(Some(0))?;
        i64::try_from(ceil_div(exact, E27)).ok()
    }

    pub fn total_paise(&self) -> Option<i64> {
        self.segments
            .keys()
            .try_fold(0i64, |total, (exchange, segment)| {
                total.checked_add(self.segment_paise(*exchange, *segment)?)
            })
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/costs/day.rs"]
mod tests;
