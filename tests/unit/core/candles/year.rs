use super::*;
use crate::candles::support::candle_fixtures;
use crate::exchange::Exchange;
use serde_json::Value;
use std::path::PathBuf;
use std::sync::OnceLock;
use time::macros::date;

const NIFTY: &str = "NSE:NIFTY50-INDEX";

fn year_root() -> PathBuf {
    candle_fixtures().join("YEAR")
}

fn manifest() -> &'static Value {
    static MANIFEST: OnceLock<Value> = OnceLock::new();
    MANIFEST.get_or_init(|| {
        let text = std::fs::read_to_string(year_root().join("manifest.json"))
            .expect("the year fixtures' manifest is committed");
        serde_json::from_str(&text).expect("the manifest is JSON")
    })
}

fn nifty(year: i32) -> YearPlace {
    YearPlace::index(Exchange::Nse, "NIFTY", year)
}

fn stocks() -> YearPlace {
    YearPlace::equity(Exchange::Nse, 2024)
}

fn int(value: &Value) -> i64 {
    value.as_i64().expect("a number")
}

#[test]
fn a_year_place_names_its_file() {
    assert_eq!(
        nifty(2024).relative(),
        PathBuf::from("1DAY/INDEX/NSE/NIFTY/2024.bin.zst")
    );
    assert_eq!(
        stocks().relative(),
        PathBuf::from("1DAY/EQUITY/NSE/2024.bin.zst")
    );
    assert_eq!(
        YearPlace::index(Exchange::Nse, "NIFTY 200", 2026).relative(),
        PathBuf::from("1DAY/INDEX/NSE/NIFTY_200/2026.bin.zst")
    );
}

#[test]
fn every_year_file_reads_as_its_manifest_says() {
    let files = manifest()["files"].as_object().unwrap();
    assert_eq!(files.len(), 3);
    for (relative, entry) in files {
        let place = match relative.as_str() {
            "1DAY/INDEX/NSE/NIFTY/2024.bin.zst" => nifty(2024),
            "1DAY/INDEX/NSE/NIFTY/2025.bin.zst" => nifty(2025),
            _ => stocks(),
        };
        assert_eq!(place.relative(), PathBuf::from(relative));
        let year = read_year(&year_root(), &place, Rows::All).expect(relative);
        assert_eq!(year.header.source, entry["source"], "{relative}");
        assert_eq!(year.header.timeframe, DAY_FOLDER);
        assert_eq!(year.header.year, place.year);
        assert_eq!(year.reading.refused_frames(), 0, "{relative}");
        let symbols: Vec<&str> = year
            .header
            .instruments
            .iter()
            .map(|item| item.symbol.as_str())
            .collect();
        let listed: Vec<&str> = entry["instruments"]
            .as_array()
            .unwrap()
            .iter()
            .map(|symbol| symbol.as_str().unwrap())
            .collect();
        assert_eq!(symbols, listed, "{relative}");
        let frames = entry["frames"].as_array().unwrap();
        assert_eq!(year.reading.frames.len(), frames.len(), "{relative}");
        for (frame, expected) in year.reading.frames.iter().zip(frames) {
            assert_eq!(frame.timestamp_ms, expected["stamp_ms"].as_u64().unwrap());
            for (cell, values) in frame
                .cells
                .iter()
                .zip(expected["cells"].as_array().unwrap())
            {
                let values = values.as_array().unwrap();
                assert_eq!(i64::from(cell.flags), int(&values[0]));
                assert_eq!(
                    [cell.open, cell.high, cell.low, cell.close],
                    [
                        int(&values[1]),
                        int(&values[2]),
                        int(&values[3]),
                        int(&values[4])
                    ]
                );
                assert_eq!(cell.volume().unwrap_or(0), values[5].as_u64().unwrap());
            }
        }
    }
}

#[test]
fn a_year_finds_its_frame_by_date_and_none_for_a_date_it_lacks() {
    let year = read_year(&year_root(), &nifty(2024), Rows::All).unwrap();
    let held = year
        .frame_on(date!(2024 - 03 - 27))
        .expect("the 27th is held");
    assert_eq!(held.timestamp_ms, 1_711_477_800_000);
    assert!(year.frame_on(date!(2024 - 12 - 31)).is_some());
    assert!(year.frame_on(date!(2024 - 03 - 28)).is_none());
    assert!(year.frame_on(date!(2025 - 01 - 01)).is_none());
}

#[test]
fn only_the_asked_stocks_are_held_and_a_stock_that_did_not_trade_has_no_candle() {
    let asked = ["NSE:TCS-EQ".to_string(), "NSE:M&M-EQ".to_string()];
    let year = read_year(&year_root(), &stocks(), Rows::Symbols(&asked)).unwrap();
    assert_eq!(year.rows, vec![0, 2]);
    let tcs = year.cell_of("NSE:TCS-EQ").unwrap();
    let traded = year.frame_on(date!(2024 - 03 - 26)).unwrap();
    assert!(traded.cells[tcs].exists());
    let quiet = year.frame_on(date!(2024 - 03 - 27)).unwrap();
    assert!(!quiet.cells[tcs].exists());
    assert!(quiet.cells[year.cell_of("NSE:M&M-EQ").unwrap()].exists());
    assert_eq!(year.cell_of("NSE:RELIANCE-EQ"), None);
}

#[test]
fn an_index_file_lists_its_one_instrument() {
    let year = read_year(&year_root(), &nifty(2025), Rows::All).unwrap();
    assert_eq!(year.header.instruments.len(), 1);
    assert_eq!(year.header.instruments[0].symbol, NIFTY);
    assert_eq!(year.header.name, "NIFTY");
    assert_eq!(year.header.source, "fyers 1D+1MIN");
}

#[test]
fn a_missing_year_is_a_read_error() {
    let error = read_year(&year_root(), &nifty(2023), Rows::All).unwrap_err();
    assert_eq!(error.kind(), "read");
}

#[test]
fn each_broken_year_file_is_refused_as_its_manifest_says() {
    let broken = manifest()["broken"].as_object().unwrap();
    assert_eq!(broken.len(), 5);
    for (name, case) in broken {
        let root = year_root().join("broken").join(name);
        let read = read_year(&root, &nifty(2024), Rows::All);
        match case.get("refused").and_then(Value::as_str) {
            Some(kind) => assert_eq!(read.unwrap_err().kind(), kind, "{name}"),
            None => {
                let year = read.expect(name);
                let stamps: Vec<u64> = year.reading.frames.iter().map(|f| f.timestamp_ms).collect();
                let kept: Vec<u64> = case["kept"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|stamp| stamp.as_u64().unwrap())
                    .collect();
                assert_eq!(stamps, kept, "{name}");
                let refused: Vec<(&str, u64)> = year
                    .reading
                    .refused
                    .iter()
                    .map(|(refusal, count)| (refusal.name(), *count))
                    .collect();
                let mut expected: Vec<(&str, u64)> = case["refused"]
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(kind, count)| (kind.as_str(), count.as_u64().unwrap()))
                    .collect();
                expected.sort_unstable();
                let mut found = refused.clone();
                found.sort_unstable();
                assert_eq!(found, expected, "{name}");
            }
        }
    }
}

#[test]
fn a_year_file_under_another_years_name_says_which_field() {
    let root = year_root().join("broken").join("wrong_year");
    let error = read_year(&root, &nifty(2024), Rows::All).unwrap_err();
    assert_eq!(
        error,
        CandleFileError::HeaderMismatch {
            field: "period",
            found: "2025".to_string(),
            expected: "2024".to_string(),
        }
    );
}
