use crate::margin::book::{Book, netted};
use crate::span::elm::ElmDay;
use crate::span::support::{
    BEGIN_OF_DAY, CONTRACT_ELM, STOCK_ELM, call, elm_of, future, put, read,
};
use crate::span::table::{Commodity, Contract};
use time::Date;
use time::macros::date;

pub const LOT: i64 = 65;
pub const WEEKLY: Date = date!(2026 - 11 - 09);
pub const NEXT_WEEKLY: Date = date!(2026 - 11 - 17);
pub const MONTHLY: Date = date!(2026 - 11 - 23);
pub const NEXT_MONTHLY: Date = date!(2026 - 12 - 29);
pub const ATM: i64 = 2_400_000;

pub fn nifty() -> Commodity {
    read(BEGIN_OF_DAY)
        .unwrap()
        .commodities
        .remove("NIFTY")
        .unwrap()
}

pub fn elm_day() -> ElmDay {
    elm_of(Some(CONTRACT_ELM), Some(STOCK_ELM), &["NIFTY", "M&M"]).unwrap()
}

pub fn short_straddle() -> [(Contract, i64); 2] {
    [(call(MONTHLY, ATM), -LOT), (put(MONTHLY, ATM), -LOT)]
}

pub fn wings() -> [(Contract, i64); 2] {
    [
        (call(MONTHLY, 2_550_000), LOT),
        (put(MONTHLY, 2_250_000), LOT),
    ]
}

pub fn iron_condor() -> Book {
    netted(short_straddle().into_iter().chain(wings()))
}

pub fn futures_calendar() -> Book {
    netted([(future(MONTHLY), LOT), (future(NEXT_MONTHLY), -LOT)])
}
