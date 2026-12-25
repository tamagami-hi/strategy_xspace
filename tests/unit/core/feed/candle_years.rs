use super::*;
use crate::archive::source::opens::take;
use crate::candles::read::read_candles;
use crate::candles::support::{candle_fixtures, copied, place, repriced};
use crate::feed::FeedError;
use crate::feed::candle_bars::FileFrame;
use crate::feed::candle_files::CandleFiles;
use crate::feed::candle_pages::{CandleRow, DAY_MS, PageAsk, day_start_ms, walk};
use crate::instrument::InstrumentKey;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use time::Date;
use time::macros::date;

const NIFTY: &str = "IDX:NSE:NIFTY";
const TCS: &str = "EQ:NSE:TCS";
const MM: &str = "EQ:NSE:M&M";
const RELIANCE: &str = "EQ:NSE:RELIANCE";
const QUIET: Date = date!(2024 - 03 - 27);
const MINUTES_ONLY: Date = date!(2024 - 03 - 28);

fn year_root() -> PathBuf {
    candle_fixtures().join("YEAR")
}

fn held() -> TempDir {
    copied(&year_root())
}

fn key(text: &str) -> InstrumentKey {
    InstrumentKey::parse(text).unwrap()
}

fn day(root: &Path, keys: &[&str], date: Date, years: &mut Years) -> DayRows {
    let keys: Vec<InstrumentKey> = keys.iter().map(|text| key(text)).collect();
    CandleFiles {
        root: root.to_path_buf(),
    }
    .rows(&keys, date, FileFrame::Day, &[], years)
    .unwrap()
}

fn year_cell(relative: &str, stamp_day: Date, column: usize) -> Vec<i64> {
    let text = std::fs::read_to_string(year_root().join("manifest.json")).unwrap();
    let manifest: serde_json::Value = serde_json::from_str(&text).unwrap();
    let stamp = day_start_ms(stamp_day);
    let frame = manifest["files"][relative]["frames"]
        .as_array()
        .unwrap()
        .iter()
        .find(|frame| frame["stamp_ms"].as_u64() == Some(stamp))
        .expect("the manifest holds the day");
    frame["cells"][column]
        .as_array()
        .unwrap()
        .iter()
        .map(|value| value.as_i64().unwrap())
        .collect()
}

fn prices(row: &CandleRow) -> Vec<i64> {
    vec![row.open, row.high, row.low, row.close]
}

#[test]
fn a_day_the_year_file_holds_is_its_candle_not_built() {
    let root = held();
    let read = day(root.path(), &[NIFTY], QUIET, &mut Years::default());
    assert_eq!(read.rows.len(), 1);
    let row = &read.rows[0];
    let cell = year_cell("1DAY/INDEX/NSE/NIFTY/2024.bin.zst", QUIET, 0);
    assert_eq!(prices(row), cell[1..5].to_vec());
    assert_eq!(row.built, Some(false));
    assert_eq!(row.ts_open_ms, day_start_ms(QUIET));
    assert_eq!(row.ts_close_ms, day_start_ms(QUIET) + DAY_MS);
    assert_eq!(row.volume, None);
    assert_eq!(read.day_files, BTreeSet::from(["fyers 1D".to_string()]));
}

#[test]
fn a_stock_with_no_candle_in_the_years_frame_has_no_day_and_its_minutes_stay_shut() {
    let root = held();
    take(root.path());
    let read = day(root.path(), &[TCS, MM], QUIET, &mut Years::default());
    let instruments: Vec<usize> = read.rows.iter().map(|row| row.instrument).collect();
    assert_eq!(instruments, vec![1]);
    let cell = year_cell("1DAY/EQUITY/NSE/2024.bin.zst", QUIET, 0);
    assert_eq!(prices(&read.rows[0]), cell[1..5].to_vec());
    assert_eq!(read.rows[0].volume, u64::try_from(cell[5]).ok());
    let opened: Vec<PathBuf> = take(root.path()).into_keys().collect();
    assert_eq!(opened, vec![PathBuf::from("1DAY/EQUITY/NSE/2024.bin.zst")]);
}

#[test]
fn a_day_the_year_file_lacks_is_built_from_its_minutes() {
    let root = held();
    let keys = [NIFTY, RELIANCE];
    let read = day(root.path(), &keys, MINUTES_ONLY, &mut Years::default());
    assert_eq!(read.rows.len(), 2);
    assert!(read.rows.iter().all(|row| row.built == Some(true)));
    assert!(read.day_files.is_empty());
    let files = CandleFiles {
        root: root.path().to_path_buf(),
    };
    let parsed: Vec<InstrumentKey> = keys.iter().map(|text| key(text)).collect();
    let minutes = files.minutes(&parsed, MINUTES_ONLY).unwrap();
    for row in &read.rows {
        let mine: Vec<_> = minutes
            .rows
            .iter()
            .filter(|minute| minute.instrument == row.instrument)
            .collect();
        assert_eq!(row.open, mine.first().unwrap().cell.open);
        assert_eq!(row.close, mine.last().unwrap().cell.close);
    }
}

#[test]
fn a_range_over_two_years_keeps_every_day_once_in_order_and_names_both_sources() {
    let root = held();
    take(root.path());
    let dates = [
        date!(2024 - 12 - 30),
        date!(2024 - 12 - 31),
        date!(2025 - 01 - 01),
        date!(2025 - 01 - 02),
        date!(2025 - 01 - 03),
    ];
    let ask = PageAsk {
        from_ms: day_start_ms(dates[0]),
        to_ms: day_start_ms(date!(2025 - 01 - 04)),
        after: None,
        rows: 100,
        bytes: usize::MAX,
    };
    let files = CandleFiles {
        root: root.path().to_path_buf(),
    };
    let keys = [key(NIFTY)];
    let mut years = Years::default();
    let page = walk(&dates, ask, &|_| 1, &|| false, |date| {
        files.rows(&keys, date, FileFrame::Day, &[], &mut years)
    })
    .unwrap();
    let opens: Vec<Date> = page
        .rows
        .iter()
        .map(|row| crate::archive::chain::header::ist_date(row.ts_open_ms).unwrap())
        .collect();
    assert_eq!(opens, dates[1..4].to_vec());
    assert!(page.rows.iter().all(|row| row.built == Some(false)));
    assert_eq!(
        page.day_files,
        BTreeSet::from(["fyers 1D".to_string(), "fyers 1D+1MIN".to_string()])
    );
    let counts = take(root.path());
    for year in ["2024", "2025"] {
        let file = PathBuf::from(format!("1DAY/INDEX/NSE/NIFTY/{year}.bin.zst"));
        assert_eq!(
            counts.get(&file).map(|count| count.opened),
            Some(1),
            "{year}"
        );
    }
}

#[test]
fn a_refused_year_file_refuses_the_day() {
    let root = year_root().join("broken").join("wrong_year");
    let keys = [key(NIFTY)];
    let error = CandleFiles { root }
        .rows(&keys, QUIET, FileFrame::Day, &[], &mut Years::default())
        .unwrap_err();
    assert!(matches!(error, FeedError::SourceRefused(_)), "{error:?}");
    assert!(
        error
            .to_string()
            .contains("1DAY/INDEX/NSE/NIFTY/2024.bin.zst")
    );
}

#[test]
fn a_year_files_refused_frames_are_counted_once() {
    let root = year_root().join("broken").join("frames");
    let files = CandleFiles { root };
    let keys = [key(NIFTY)];
    let mut years = Years::default();
    let first = files
        .rows(
            &keys,
            date!(2024 - 03 - 26),
            FileFrame::Day,
            &[],
            &mut years,
        )
        .unwrap();
    let second = files
        .rows(
            &keys,
            date!(2024 - 03 - 28),
            FileFrame::Day,
            &[],
            &mut years,
        )
        .unwrap();
    assert_eq!(first.refused_frames, 4);
    assert_eq!(second.refused_frames, 0);
    assert_eq!(first.rows.len() + second.rows.len(), 2);
}

#[test]
fn a_minute_frame_never_reads_a_year_file() {
    let root = held();
    take(root.path());
    let keys = [key(NIFTY)];
    let files = CandleFiles {
        root: root.path().to_path_buf(),
    };
    files
        .rows(&keys, QUIET, FileFrame::Minute, &[], &mut Years::default())
        .unwrap();
    let opened = take(root.path());
    assert!(opened.keys().all(|path| !path.starts_with("1DAY")));
}

#[test]
fn only_the_year_in_hand_is_kept() {
    let root = held();
    let mut years = Years::default();
    for (date, year) in [(QUIET, 2024), (date!(2025 - 01 - 02), 2025)] {
        day(root.path(), &[NIFTY, TCS], date, &mut years);
        assert!(!years.held.is_empty());
        assert!(years.held.keys().all(|place| place.year == year), "{year}");
    }
}

const EQUITY_YEAR: &str = "1DAY/EQUITY/NSE/2024.bin.zst";
const EQUITY_MINUTES: &str = "1MIN/EQUITY/NSE/2024/2024-03-28.bin.zst";

#[test]
fn a_daily_candle_with_a_price_of_0_is_no_candle_and_its_minutes_stay_shut() {
    for price in 0..4 {
        let root = held();
        let file = root.path().join(EQUITY_YEAR);
        repriced(&file, day_start_ms(QUIET), (0, price), 0);
        take(root.path());
        let read = day(root.path(), &[MM, NIFTY], QUIET, &mut Years::default());
        let instruments: Vec<usize> = read.rows.iter().map(|row| row.instrument).collect();
        assert_eq!(instruments, [1], "price {price}");
        let opened = take(root.path());
        assert!(opened.keys().all(|path| path.starts_with("1DAY")));
    }
}

#[test]
fn a_daily_candle_of_one_paisa_keeps_its_price() {
    let root = held();
    let file = root.path().join(EQUITY_YEAR);
    repriced(&file, day_start_ms(QUIET), (0, 2), 1);
    let read = day(root.path(), &[MM], QUIET, &mut Years::default());
    assert_eq!(read.rows[0].low, 1);
}

#[test]
fn a_daily_bar_built_from_minutes_one_of_which_is_priced_0_is_no_bar() {
    let root = held();
    let files = CandleFiles {
        root: root.path().to_path_buf(),
    };
    let minutes = files.minutes(&[key(RELIANCE)], MINUTES_ONLY).unwrap();
    let first = minutes.rows[0].start_ms;
    let listed = read_candles(
        root.path(),
        &place(EQUITY_MINUTES),
        Rows::Symbols(&["NSE:RELIANCE-EQ".to_string()]),
    );
    let column = listed.unwrap().rows[0];
    let keys = [RELIANCE, NIFTY];
    repriced(&root.path().join(EQUITY_MINUTES), first, (column, 2), 0);
    let read = day(root.path(), &keys, MINUTES_ONLY, &mut Years::default());
    let instruments: Vec<usize> = read.rows.iter().map(|row| row.instrument).collect();
    assert_eq!(instruments, [1]);
}
