use std::sync::{PoisonError, RwLock};
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LotRise {
    pub symbol: String,
    pub day: Date,
    pub first_day: Option<Date>,
    pub earliest: Option<Date>,
    pub was: i32,
    pub lot: i32,
    pub is_split_or_bonus: bool,
}

#[derive(Debug, Default)]
pub struct LotRises(RwLock<Option<Vec<LotRise>>>);

impl LotRises {
    pub fn keep(&self, rises: Vec<LotRise>) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = Some(rises);
    }

    pub fn read(&self) -> Option<Vec<LotRise>> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
