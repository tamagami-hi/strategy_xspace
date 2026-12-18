use crate::archive::chain::columns::Side as ChainSide;
use crate::archive::support::{Cell, cell_frame, write_day_file};
use crate::clock::unix_second;
use crate::greeks::black76;
use crate::tables::RiskFreeRateRow;
use time::macros::{date, time};
use time::{Date, Time};

pub(super) const DAY: Date = date!(2026 - 10 - 28);
pub(super) const ATM: i64 = 2_500_000;
pub(super) const RATE: RiskFreeRateRow = RiskFreeRateRow {
    id: 7,
    effective_from: date!(2026 - 01 - 01),
    rate_ppb: 52_500_000,
};
const STEP: i64 = 10_000;
const WIDTH: i64 = 6;
const SIGMA: f64 = 0.15;
const YEARS: f64 = 6.25 / 365.0;
const SPREAD: i64 = 100;
const PUT_LTP_SHARE: f64 = 0.8;
pub(super) const MISSING: Time = time!(09:22:00);
pub(super) const CHANGED: Time = time!(09:22:01);
pub(super) const JUMPED: Time = time!(09:24:13);

pub(super) fn second(at: Time) -> u64 {
    unix_second(DAY, at)
}

pub(super) fn ms(at: Time) -> i64 {
    second(at) as i64 * 1_000
}

pub(super) fn strikes() -> Vec<i64> {
    (-WIDTH..=WIDTH).map(|step| ATM + step * STEP).collect()
}

fn model(side: ChainSide, strike: i64) -> i64 {
    let rate = RATE.rate_ppb as f64 / 1e9;
    let forward = ATM as f64 / 100.0 * (rate * YEARS).exp();
    let values = black76(side, forward, strike as f64 / 100.0, YEARS, rate, SIGMA).unwrap();
    (values.price * 100.0).round() as i64
}

pub(super) fn scale(side: ChainSide, at: u64) -> f64 {
    match side {
        ChainSide::Call if at >= second(JUMPED) => 1.5,
        ChainSide::Call if at >= second(CHANGED) => 0.7,
        ChainSide::Put if at >= second(CHANGED) => 1.3,
        _ => 1.0,
    }
}

pub(super) fn mid(side: ChainSide, strike: i64, at: u64) -> i64 {
    (model(side, strike) as f64 * scale(side, at)).round() as i64
}

pub(super) fn ltp(side: ChainSide, strike: i64, at: u64) -> i64 {
    let share = if side == ChainSide::Put {
        PUT_LTP_SHARE
    } else {
        1.0
    };
    (mid(side, strike, at) as f64 * share).round() as i64
}

fn cell(side: ChainSide, strike: i64, at: u64) -> Cell {
    let middle = mid(side, strike, at);
    Cell {
        ltp: ltp(side, strike, at),
        oi: 1_000,
        volume: (at - second(time!(09:15))) as i64 + 1,
        bid: (middle - SPREAD).max(5),
        ask: middle + SPREAD,
    }
}

pub(super) fn day() -> tempfile::TempDir {
    let morning = second(time!(09:15))..=second(time!(09:45));
    let close = second(time!(15:15))..=second(time!(15:15:05));
    let frames: Vec<Vec<u8>> = morning
        .chain(close)
        .filter(|at| *at != second(MISSING))
        .map(|at| {
            let rows: Vec<(i64, Cell, Cell)> = strikes()
                .into_iter()
                .map(|strike| {
                    let call = cell(ChainSide::Call, strike, at);
                    (strike, call, cell(ChainSide::Put, strike, at))
                })
                .collect();
            cell_frame(at * 1_000, ATM, &rows)
        })
        .collect();
    let root = tempfile::tempdir().unwrap();
    let records: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day_file(root.path(), "NIFTY", "2026-10-28", "2026-11-03", &records);
    root
}
