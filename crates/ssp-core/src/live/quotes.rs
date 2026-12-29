use crate::archive::chain::columns::Side;
use crate::live::rows::Row;
use time::Date;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Quote {
    pub last: Option<i64>,
    pub heard: Option<u64>,
}

pub type Sides = [Option<Quote>; 2];

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Quotes {
    pub expiry: Date,
    pub second: u64,
    pub index: Option<i64>,
    pub vix: Option<i64>,
    pub strikes: Vec<(i64, Sides)>,
}

impl Quotes {
    pub fn of_row(expiry: Date, row: &Row) -> Self {
        let quote = |side: Side, at: usize| {
            let last = row.side(side)[at].traded();
            Some(Quote { last, heard: None })
        };
        let strikes = row.strikes.iter().enumerate();
        Self {
            expiry,
            second: row.second(),
            index: row.spot,
            vix: row.vix,
            strikes: strikes
                .map(|(at, strike)| (*strike, [Side::Call, Side::Put].map(|side| quote(side, at))))
                .collect(),
        }
    }
}

#[cfg(test)]
#[path = "../../../../tests/unit/core/live/quotes.rs"]
mod tests;
