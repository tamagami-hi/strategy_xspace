use std::sync::{PoisonError, RwLock};
use time::Date;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LotRise {
    pub symbol: String,
    pub day: Date,
    pub was: i32,
    pub lot: i32,
}

#[derive(Debug, Default)]
pub struct LotRises(RwLock<Vec<LotRise>>);

impl LotRises {
    pub fn keep(&self, rises: Vec<LotRise>) {
        *self.0.write().unwrap_or_else(PoisonError::into_inner) = rises;
    }

    pub fn read(&self) -> Vec<LotRise> {
        self.0
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}
