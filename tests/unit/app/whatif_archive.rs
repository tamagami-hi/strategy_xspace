use super::quoted::{Rows, frame, write_day};
use ssp_core::archive::chain::columns::Side;
use ssp_core::clock::unix_second;
use ssp_core::greeks::black76;
use std::path::Path;
use time::Date;
use time::macros::{date, time};

const FRIDAY: Date = date!(2026 - 10 - 23);
const MONDAY: Date = date!(2026 - 10 - 26);
const EXPIRY: Date = date!(2026 - 10 - 27);
const MINUTES: u64 = 360;
const YEAR: f64 = 365.0 * 86_400.0;

fn rows(index: f64, second: u64) -> Rows {
    let years = (unix_second(EXPIRY, time!(15:30)) - second) as f64 / YEAR;
    let quoted = |side: Side, strike: i64| {
        let sigma = 0.13 - 0.4 * (strike as f64 / index).ln();
        let priced = black76(side, index, strike as f64, years, 0.06, sigma);
        let paise = priced.unwrap().price * 100.0;
        [(paise * 0.99).floor() as i64, (paise * 1.01).ceil() as i64]
    };
    (-6..=6)
        .map(|at| 14_000 + 50 * at)
        .map(|strike| {
            (
                strike * 100,
                quoted(Side::Call, strike),
                quoted(Side::Put, strike),
            )
        })
        .collect()
}

pub(super) fn a_whole_monday(root: &Path) {
    let minute = |date: Date, minute: u64| {
        let index = 14_000.0 - 0.1 * minute as f64;
        let second = unix_second(date, time!(9:15)) + 60 * minute - 1;
        frame(
            second * 1_000,
            (index * 100.0).round() as i64,
            &rows(index, second),
        )
    };
    let expiry = EXPIRY.to_string();
    let friday = [minute(FRIDAY, 1)];
    write_day(root, &FRIDAY.to_string(), &expiry, &friday);
    let monday: Vec<Vec<u8>> = (1..=MINUTES).map(|at| minute(MONDAY, at)).collect();
    write_day(root, &MONDAY.to_string(), &expiry, &monday);
}
