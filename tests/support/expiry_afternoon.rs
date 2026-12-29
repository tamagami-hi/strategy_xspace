use super::whatif_files::{Made, NOT_TRADED};
use ssp_core::archive::chain::columns::Side;
use std::path::Path;
use time::Date;
use time::macros::date;

pub const DAY: Date = date!(2022 - 06 - 09);
pub const MINUTE: usize = 344;
pub const LEVEL: i64 = 2_500_300;
pub const SAVED_IV_PERCENT: f64 = 4.0;
pub const SAVED_DELTA: f64 = 0.62;
pub const DEEP: i64 = 2_460_000;
pub const DEEPER: i64 = 2_440_000;
pub const QUIET: i64 = 2_530_000;

const CLOSES: [(Side, i64, i64); 4] = [
    (Side::Call, DEEP, LEVEL - DEEP - 500),
    (Side::Call, DEEPER, LEVEL - DEEPER - 500),
    (Side::Put, DEEPER, 90_000_000),
    (Side::Call, QUIET, NOT_TRADED),
];

pub fn write(candles: &Path) {
    let made = Made {
        saved: Some([SAVED_IV_PERCENT, SAVED_DELTA]),
        closes: &CLOSES,
        ..Made::of(&[LEVEL; MINUTE + 2])
    };
    made.write_chain_of((DAY, DAY), candles);
}
