use super::*;
use crate::candles::frame::Cell;
use crate::candles::header::Schema;
use crate::candles::names::Timeframe;
use crate::candles::support::{
    EQUITY_V1, EQUITY_V2, OVERLAP_CHAIN, assert_tally, candle_fixtures, manifest, number, ohlc,
    path_week, place,
};
use serde_json::Value;
use std::mem::size_of;
use std::path::Path;

fn stamps(entry: &Value) -> Vec<u64> {
    entry["stamps"]
        .as_array()
        .unwrap()
        .iter()
        .map(number)
        .collect()
}

fn check_chain(root: &Path, relative: &str, entry: &Value) {
    let day = read_chain(root, &place(relative)).expect(relative);
    let frames = &day.reading.frames;
    assert!(day.reading.refused.is_empty(), "{relative}");
    assert_eq!(
        frames.iter().map(|f| f.timestamp_ms).collect::<Vec<_>>(),
        stamps(entry)
    );
    assert_eq!(
        day.reading.body_bytes,
        number(&entry["body_bytes"]),
        "{relative}"
    );
    assert_eq!(
        day.reading.compressed_bytes,
        number(&entry["bytes"]),
        "{relative}"
    );
    let header = &entry["header"];
    assert_eq!(
        day.header.expiry_date.to_string(),
        header["expiry_date"],
        "{relative}"
    );
    assert_eq!(day.header.spot_symbol, header["spot_symbol"], "{relative}");
    assert_eq!(day.header.vix_symbol, header["vix_symbol"], "{relative}");
    assert_eq!(
        day.header.atm_strike_paise,
        header["atm_strike_paise"].as_i64().unwrap()
    );
    let tallies = &entry["tallies"];
    let spots: Vec<Cell> = frames.iter().map(|f| f.spot).collect();
    let vixes: Vec<Cell> = frames.iter().map(|f| f.vix).collect();
    let calls: Vec<Cell> = frames.iter().flat_map(|f| f.calls.clone()).collect();
    let puts: Vec<Cell> = frames.iter().flat_map(|f| f.puts.clone()).collect();
    assert_tally(&spots, &tallies["spot"], &format!("{relative} spot"));
    assert_tally(&vixes, &tallies["vix"], &format!("{relative} vix"));
    assert_tally(&calls, &tallies["calls"], &format!("{relative} calls"));
    assert_tally(&puts, &tallies["puts"], &format!("{relative} puts"));
}

fn check_candles(root: &Path, relative: &str, entry: &Value) {
    let day = read_candles(root, &place(relative), Rows::All).expect(relative);
    assert!(day.reading.refused.is_empty(), "{relative}");
    let frames = &day.reading.frames;
    assert_eq!(
        frames.iter().map(|f| f.timestamp_ms).collect::<Vec<_>>(),
        stamps(entry)
    );
    assert_eq!(
        day.reading.body_bytes,
        number(&entry["body_bytes"]),
        "{relative}"
    );
    assert_eq!(
        u64::from(day.header.schema_version),
        number(&entry["version"])
    );
    let symbols: Vec<&str> = day
        .header
        .instruments
        .iter()
        .map(|i| i.symbol.as_str())
        .collect();
    let listed: Vec<&str> = entry["header"]["instruments"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["symbol"].as_str().unwrap())
        .collect();
    assert_eq!(symbols, listed, "{relative}");
    let cells: Vec<Cell> = frames.iter().flat_map(|f| f.cells.clone()).collect();
    assert_tally(&cells, &entry["tallies"]["instruments"], relative);
}

#[test]
fn every_fixture_day_decodes_to_the_python_decoders_manifest() {
    check_listed("files", "OHLC/", &ohlc(), 14);
}

#[test]
fn every_path_week_day_decodes_to_the_python_decoders_manifest() {
    check_listed("path_files", "PATH/", &path_week(), 14);
}

#[test]
fn every_run_week_day_decodes_to_the_python_decoders_manifest() {
    let fixtures = candle_fixtures();
    check_listed("run_files", "RUN/", &fixtures.join("RUN"), 10);
    check_listed("run_b_files", "RUN_B/", &fixtures.join("RUN_B"), 10);
}

fn check_listed(key: &str, top: &str, root: &Path, count: usize) {
    let files = manifest()[key].as_array().unwrap();
    assert_eq!(files.len(), count);
    for entry in files {
        let relative = entry["path"].as_str().unwrap().strip_prefix(top).unwrap();
        match Schema::of(place(relative).segment) {
            Schema::Chain => check_chain(root, relative, entry),
            Schema::Candles => check_candles(root, relative, entry),
        }
    }
}

#[test]
fn a_value_whose_flag_is_off_is_unknown_never_zero() {
    let day = read_chain(&ohlc(), &place(OVERLAP_CHAIN)).unwrap();
    let frames = &day.reading.frames;
    let missing = frames[2].calls[0];
    assert_eq!(missing.flags, 0);
    assert_eq!(
        (
            missing.close(),
            missing.volume(),
            missing.oi(),
            missing.iv()
        ),
        (None, None, None, None)
    );
    let no_oi = frames[3].puts[4];
    assert_eq!((no_oi.oi(), no_oi.close().is_some()), (None, true));
    let no_greeks = frames[0].calls[4];
    assert_eq!(
        [
            no_greeks.iv(),
            no_greeks.delta(),
            no_greeks.gamma(),
            no_greeks.theta(),
            no_greeks.vega()
        ],
        [None; 5]
    );
    assert_eq!(no_greeks.oi(), Some(50_000 + 4_000));
    let no_iv = frames[4].puts[1];
    assert_eq!((no_iv.iv(), no_iv.delta()), (None, Some(-0.375)));
    assert_eq!(frames[7].vix.close(), None);
    assert_eq!(frames[7].spot.close(), Some(2_420_000 + 500 * 8 + 40));
}

#[test]
fn a_schema_1_file_reads_with_every_greek_unknown() {
    let day = read_candles(&ohlc(), &place(EQUITY_V1), Rows::All).unwrap();
    assert!(!day.header.has_greeks());
    let cells: Vec<Cell> = day
        .reading
        .frames
        .iter()
        .flat_map(|f| f.cells.clone())
        .collect();
    assert_eq!(cells.len(), 20 * 3);
    assert!(cells.iter().all(|c| c.iv().is_none() && c.vega().is_none()));
    assert_eq!(cells.iter().filter(|c| c.close().is_some()).count(), 59);
}

#[test]
fn only_the_asked_rows_are_held() {
    let at = place(EQUITY_V2);
    let asked = ["NSE:M&M-EQ".to_string(), "NSE:ABSENT-EQ".to_string()];
    let one = read_candles(&ohlc(), &at, Rows::Symbols(&asked)).unwrap();
    let all = read_candles(&ohlc(), &at, Rows::All).unwrap();
    let none = read_candles(&ohlc(), &at, Rows::Symbols(&[])).unwrap();
    let heap = |day: &CandleDay| -> usize {
        day.reading
            .frames
            .iter()
            .map(|f| f.cells.capacity() * size_of::<Cell>())
            .sum()
    };
    assert_eq!(one.rows, vec![0]);
    assert_eq!(heap(&one), 30 * size_of::<Cell>());
    assert_eq!(heap(&all), 3 * 30 * size_of::<Cell>());
    assert_eq!(heap(&none), 0);
    assert_eq!(none.reading.frames.len(), 30);
    assert_eq!(
        (one.cell_of("NSE:M&M-EQ"), one.cell_of("NSE:TCS-EQ")),
        (Some(0), None)
    );
    assert_eq!(one.reading.frames[15].cells[0].close(), None);
    assert_eq!(
        one.reading.frames[14].cells[0].close(),
        Some(195_000 + 5 * 14 + 40)
    );
    assert_eq!(all.reading.frames[20].cells[2].volume(), None);
    assert_eq!(
        all.reading.frames[20].cells[2].close(),
        Some(390_000 + 5 * 20 + 40)
    );
}

#[test]
fn a_candle_closes_one_step_after_its_start() {
    let day = read_chain(&ohlc(), &place(OVERLAP_CHAIN)).unwrap();
    let start = day.reading.frames[0].timestamp_ms;
    assert_eq!(day.close_second(0), start / 1000 + 60);
    let stock = read_candles(&ohlc(), &place(EQUITY_V2), Rows::Symbols(&[])).unwrap();
    assert_eq!(
        stock.close_second(1),
        stock.reading.frames[1].timestamp_ms / 1000 + 60
    );
    let five = Timeframe::from_folder("5MIN").unwrap();
    assert_eq!(five.close_second(1_711_597_500_000), 1_711_597_500 + 300);
}

#[test]
fn a_missing_file_is_refused_as_unreadable() {
    let error = read_chain(
        &ohlc(),
        &place("1MIN/CHAIN/NSE/NIFTY/2026/2026-10-28.bin.zst"),
    )
    .unwrap_err();
    assert_eq!(error.kind(), "read");
}
