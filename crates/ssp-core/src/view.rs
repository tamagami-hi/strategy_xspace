pub mod bars;

use crate::archive::chain::columns::{PriceField, QuantityField, Side};
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::registry::key::{Index, Key};
use crate::registry::table::Registry;
use std::sync::Arc;
use time::Date;

#[derive(Debug, Clone)]
pub struct View<'r> {
    day: Arc<DayColumns>,
    ids: &'r Registry,
    index: Option<Index>,
    now: Option<u64>,
    latest: Option<usize>,
}

#[derive(Debug, Clone, Copy)]
pub struct Snapshot<'v> {
    day: &'v DayColumns,
    view: &'v View<'v>,
    frame: usize,
    now: u64,
}

impl<'r> View<'r> {
    pub fn new(day: Arc<DayColumns>, ids: &'r Registry) -> Self {
        let index = Index::classified(day.underlying());
        Self {
            day,
            ids,
            index,
            now: None,
            latest: None,
        }
    }

    pub fn advance(&mut self, second: u64) {
        self.now = Some(second);
        self.latest = self.day.at_or_before(second);
    }

    pub fn now(&self) -> Option<u64> {
        self.now
    }

    pub fn latest(&self) -> Option<Snapshot<'_>> {
        self.snapshot(self.latest?)
    }

    pub fn at(&self, second: u64) -> Option<Snapshot<'_>> {
        if second > self.now? {
            return None;
        }
        self.snapshot(self.day.at_second(second)?)
    }

    pub fn captured(&self) -> impl Iterator<Item = Snapshot<'_>> + '_ {
        let visible = self.latest.map_or(0, |latest| latest + 1);
        (0..visible).filter_map(|frame| self.snapshot(frame))
    }

    pub fn spot_id(&self) -> Option<u32> {
        self.ids.id(&Key::IndexSpot(self.index?))
    }

    pub fn vix_id(&self) -> Option<u32> {
        self.ids.id(&Key::IndiaVix)
    }

    fn snapshot(&self, frame: usize) -> Option<Snapshot<'_>> {
        Some(Snapshot {
            day: &self.day,
            view: self,
            frame,
            now: self.now?,
        })
    }
}

impl Snapshot<'_> {
    pub fn underlying(&self) -> Underlying {
        self.day.underlying()
    }

    pub fn date(&self) -> Date {
        self.day.date()
    }

    pub fn expiry_date(&self) -> Date {
        self.day.expiry_date()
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

    pub fn spot(&self) -> Option<i64> {
        self.day.spot(self.frame)
    }

    pub fn vix(&self) -> Option<i64> {
        self.day.vix(self.frame)
    }

    pub fn strikes(&self) -> &[i64] {
        self.day.strikes(self.frame)
    }

    pub fn position_of(&self, strike_paise: i64) -> Option<usize> {
        self.strikes().binary_search(&strike_paise).ok()
    }

    pub fn atm(&self) -> Option<usize> {
        nearest_strike(self.strikes(), self.spot()?)
    }

    pub fn price(&self, side: Side, field: PriceField, position: usize) -> Option<i64> {
        self.day.price(self.frame, side, field, position)
    }

    pub fn quantity(&self, side: Side, field: QuantityField, position: usize) -> u64 {
        self.day.quantity(self.frame, side, field, position)
    }

    pub fn security_id(&self, side: Side, position: usize) -> Option<u32> {
        let key = Key::IndexOption {
            index: self.view.index?,
            expiry: self.day.expiry_date(),
            strike_paise: self.strikes()[position],
            side,
        };
        self.view.ids.id(&key)
    }
}

pub fn nearest_strike(strikes: &[i64], spot: i64) -> Option<usize> {
    let above = strikes.partition_point(|strike| *strike < spot);
    let below = above.checked_sub(1);
    match (below, strikes.get(above)) {
        (Some(below), Some(upper)) if upper - spot < spot - strikes[below] => Some(above),
        (Some(below), _) => Some(below),
        (None, Some(_)) => Some(above),
        (None, None) => None,
    }
}

#[cfg(test)]
#[path = "../../../tests/unit/core/view.rs"]
mod tests;
