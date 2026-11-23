use crate::results::trades::OptionType;
use crate::span::name::{Kind, SpanName};
use crate::span::read::read_span;
use crate::span::refusal::Refusal;
use crate::span::table::{Contract, SpanTable};
use time::Date;
use time::macros::date;

pub const DAY: Date = date!(2026 - 11 - 04);
pub const BEGIN_OF_DAY: &str = include_str!("../../../fixtures/margin/nsccl.20261104.i1.spn");

pub fn name_of(date: Date, kind: Kind) -> SpanName {
    SpanName { date, kind }
}

pub fn read(text: &str) -> Result<SpanTable, Refusal> {
    read_span(text.as_bytes(), name_of(DAY, Kind::BeginOfDay))
}

pub fn edited(from: &str, to: &str) -> String {
    assert!(BEGIN_OF_DAY.contains(from), "the fixture holds no {from}");
    BEGIN_OF_DAY.replacen(from, to, 1)
}

pub fn future(expiry: Date) -> Contract {
    Contract::Future { expiry }
}

pub fn call(expiry: Date, strike: i64) -> Contract {
    let side = OptionType::Ce;
    Contract::Option {
        expiry,
        side,
        strike,
    }
}

pub fn put(expiry: Date, strike: i64) -> Contract {
    let side = OptionType::Pe;
    Contract::Option {
        expiry,
        side,
        strike,
    }
}
