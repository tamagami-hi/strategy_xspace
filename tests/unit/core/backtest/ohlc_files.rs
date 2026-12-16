use crate::backtest::ohlc_support::{
    OhlcBench, THURSDAY, WEDNESDAY, candles, ohlc_fields, put_credit, run_week,
};
use crate::backtest::record::RUN_FILE;
use crate::backtest::support::{Bench, example, fields, files_in, read_only};
use crate::candles::path::PathOrder;
use crate::candles::support::path_week;
use crate::results::daily::{DAILY_FILE, DailyRow, DataSource};
use crate::results::fills::{FILLS_FILE, Fill};
use crate::results::table::read_table;
use serde_json::{Value, json};
use std::fs;
use std::path::Path;
use time::macros::date;

fn bytes_of(folder: &Path) -> Vec<(String, Vec<u8>)> {
    files_in(folder)
        .into_iter()
        .map(|file| {
            let bytes = fs::read(folder.join(&file)).unwrap();
            (file, bytes)
        })
        .collect()
}

const INSTRUMENTS: &str = "instruments.json";

#[test]
fn fills_carry_their_keys() {
    let root = run_week();
    let bench = OhlcBench::new();
    let stored = bench.archive.join("registry.v1.log");
    fs::write(&stored, b"a stored registry the run must not touch").unwrap();
    let before = fs::read(&stored).unwrap();
    let document = read_only(&put_credit());
    let fields = ohlc_fields(WEDNESDAY, THURSDAY);
    let (folder, result) = bench.run(&document, fields, &candles(&root, PathOrder::Adverse));
    result.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let keys: Vec<(u16, String)> = fills
        .iter()
        .map(|fill| (fill.leg, fill.key.to_string()))
        .collect();
    let (short, long) = (
        "OPT:NFO:NIFTY:2026-08-04:2500000:PE".to_string(),
        "OPT:NFO:NIFTY:2026-08-04:2480000:PE".to_string(),
    );
    let pair = [(0, short), (1, long)];
    let expected: Vec<(u16, String)> = pair.iter().cycle().take(8).cloned().collect();
    assert_eq!(keys, expected);
    assert!(!folder.path().join(INSTRUMENTS).exists());
    assert_eq!(fs::read(&stored).unwrap(), before);
}

#[test]
fn an_ohlc_run_json_names_its_candles_and_each_days_chain_expiry() {
    let root = run_week();
    let document = read_only(&put_credit());
    let fields = ohlc_fields(WEDNESDAY, THURSDAY);
    let (folder, result) =
        OhlcBench::new().run(&document, fields, &candles(&root, PathOrder::LowFirst));
    let summary = result.unwrap();
    let run: Value =
        serde_json::from_slice(&fs::read(folder.path().join(RUN_FILE)).unwrap()).unwrap();
    assert_eq!(
        (&run["data_mode"], &run["bar_timeframe"], &run["fill_model"]),
        (&json!("ohlc"), &json!("1m"), &json!("next_bar_open"))
    );
    assert_eq!(
        run["candles"],
        json!({ "path": "low_first", "slippage_paise": 50, "iv": null })
    );
    assert_eq!(
        run["chain_expiries"],
        json!({ "2026-07-29": "2026-08-04", "2026-07-30": "2026-08-04" })
    );
    assert_eq!(run.get("held_decisions"), None);
    let days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    let sources: Vec<_> = days.iter().map(|day| day.data_source).collect();
    assert_eq!(sources, [Some(DataSource::Candles); 2]);
    assert!(summary.metrics.labels.contains(
        &"OHLC 1m (FYERS): path low_first, slippage ₹0.50 per unit a fill, IV not read; fills approximate (no quotes)"
            .to_string()
    ));
}

#[test]
fn the_same_ohlc_run_twice_writes_the_same_bytes() {
    let root = run_week();
    let document = read_only(&put_credit());
    let fields = ohlc_fields(WEDNESDAY, THURSDAY);
    let bench = OhlcBench::new();
    let (first, done) = bench.run(&document, fields, &candles(&root, PathOrder::Adverse));
    done.unwrap();
    let (second, done) = bench.run(&document, fields, &candles(&root, PathOrder::Adverse));
    done.unwrap();
    assert_eq!(bytes_of(first.path()), bytes_of(second.path()));
}

#[test]
fn a_per_second_run_writes_no_candle_keys_and_no_instruments() {
    let bench = Bench::examples();
    let (folder, result) = bench.run(
        &example(),
        fields(date!(2026 - 10 - 20), date!(2026 - 10 - 28)),
    );
    result.unwrap();
    let run: Value =
        serde_json::from_slice(&fs::read(folder.path().join(RUN_FILE)).unwrap()).unwrap();
    assert!(run.get("candles").is_none() && run.get("chain_expiries").is_none());
    assert!(!folder.path().join(INSTRUMENTS).exists());
    let days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    assert!(
        days.iter()
            .all(|day| day.data_source.is_none() || day.data_source == Some(DataSource::Archive))
    );
    let root = run_week();
    let document = read_only(&put_credit());
    let fields = ohlc_fields(WEDNESDAY, THURSDAY);
    let (candled, result) =
        OhlcBench::new().run(&document, fields, &candles(&root, PathOrder::Adverse));
    result.unwrap();
    assert!(!candled.path().join(INSTRUMENTS).exists());
}

#[test]
fn on_dates_the_archive_also_holds_only_the_candle_files_are_read() {
    let root = path_week();
    let document = read_only(&put_credit());
    let fields = ohlc_fields(date!(2026 - 08 - 31), date!(2026 - 09 - 01));
    let archived = Bench::archive();
    let mut beside = OhlcBench::new();
    beside.archive = archived.archive.clone();
    let alone = OhlcBench::new();
    let (with_archive, done) = beside.run(&document, fields, &candles(&root, PathOrder::Adverse));
    done.unwrap();
    let (without, done) = alone.run(&document, fields, &candles(&root, PathOrder::Adverse));
    done.unwrap();
    let fills: Vec<Fill> = read_table(&with_archive.path().join(FILLS_FILE)).unwrap();
    assert!(!fills.is_empty());
    assert_eq!(bytes_of(with_archive.path()), bytes_of(without.path()));
}

fn gaps_of(root: &Path, from: time::Date, to: time::Date) -> Vec<Option<i32>> {
    let document = read_only(&put_credit());
    let fields = ohlc_fields(from, to);
    let (folder, result) =
        OhlcBench::new().run(&document, fields, &candles(root, PathOrder::Adverse));
    result.unwrap();
    let days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    days.iter()
        .map(|day| day.data_source.map(|_| day.gaps))
        .collect()
}

#[test]
fn a_candle_days_gaps_are_the_window_seconds_its_frames_do_not_cover() {
    assert_eq!(
        gaps_of(&run_week(), WEDNESDAY, THURSDAY),
        [Some(0), Some(0)]
    );
    let monday = date!(2026 - 08 - 31);
    assert_eq!(gaps_of(&path_week(), monday, monday), [Some(60)]);
}
