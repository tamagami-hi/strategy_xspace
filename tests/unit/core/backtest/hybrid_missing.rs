use super::stock_tests::{CANDLE_DAY, SECOND_DAY, StockBench, opening_at_0915, sources};
use super::tests::{HybridBench, LAST_SECOND_DAY, days_of, fills_of, hybrid_fields};
use crate::archive::support::fixtures;
use crate::backtest::hybrid::Prefer;
use crate::backtest::input::{REFUSED_CANDLE_FILE, RunError};
use crate::backtest::ohlc_stock_support::sids;
use crate::backtest::ohlc_support::{MONDAY, hybrid_seam, put_credit};
use crate::backtest::support::read_only;
use crate::backtest::walk::SOURCE_FALLBACK;
use crate::candles::support::copied;
use crate::results::daily::{DataSource, DayStatus};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::table::read_table;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use tempfile::TempDir;
use time::Date;

const EQUITY: &str = "1MIN/EQUITY/NSE/2026/2026-10-29.bin.zst";
const FUTURES: &str = "1MIN/FUTURES/NSE/M_M/2026/2026-10-29.bin.zst";
const NO_CASH: &str =
    "no NSE:M&M-EQ candle in the EQUITY file of 2026-10-29, which a run with an equity leg reads";
const NO_FUTURES: &str =
    "no candle futures file for M&M on 2026-10-29, which a run with a future leg reads";

fn holding(files: &[&str]) -> TempDir {
    let root = tempfile::tempdir().unwrap();
    for file in files {
        let to = root.path().join(file);
        fs::create_dir_all(to.parent().unwrap()).unwrap();
        fs::copy(sids().join(file), to).unwrap();
    }
    root
}

fn fallbacks(folder: &Path) -> Vec<(Date, String)> {
    let events: Vec<Event> = read_table(&folder.join(EVENTS_FILE)).unwrap();
    events
        .into_iter()
        .filter(|event| event.kind == SOURCE_FALLBACK)
        .map(|event| (event.date, event.detail))
        .collect()
}

#[test]
fn a_minutes_first_stock_run_takes_the_archive_s_seconds_on_a_day_one_leg_has_no_candle() {
    let document = read_only(&opening_at_0915());
    let range = (CANDLE_DAY, SECOND_DAY);
    for (held, why) in [(FUTURES, NO_CASH), (EQUITY, NO_FUTURES)] {
        let root = holding(&[held]);
        let bench = StockBench::both_days().on_candles_of(root.path());
        let (folder, result) = bench.hybrid(&document, range, Prefer::Minutes);
        let summary = result.unwrap();
        assert!(summary.left_out.is_empty(), "{:?}", summary.left_out);
        let on_seconds = [CANDLE_DAY, SECOND_DAY].map(|day| (day, Some(DataSource::Archive)));
        assert_eq!(sources(folder.path()), on_seconds, "{held}");
        let (seconds, ran) = bench.per_second(&document, range);
        ran.unwrap();
        assert_eq!(days_of(folder.path()), days_of(seconds.path()), "{held}");
        assert_eq!(fills_of(folder.path()), fills_of(seconds.path()), "{held}");
        let named = fallbacks(folder.path());
        assert_eq!(named[0].0, CANDLE_DAY);
        let said = format!(
            "FYERS's candle day 2026-10-29 is left out (no_data: {why}), so it runs per second from the archive (PRJ-17: minutes first)"
        );
        assert!(named[0].1.contains(&said), "{}", named[0].1);
    }
}

#[test]
fn a_day_neither_source_holds_whole_is_left_out_naming_the_missing_candle() {
    let document = read_only(&opening_at_0915());
    let root = holding(&[FUTURES]);
    for prefer in Prefer::ALL {
        let bench = StockBench::second_day_only().on_candles_of(root.path());
        let (folder, result) = bench.hybrid(&document, (CANDLE_DAY, SECOND_DAY), prefer);
        let summary = result.unwrap();
        let named: Vec<(Date, &str, &str)> = summary
            .left_out
            .iter()
            .map(|out| (out.date, out.status.as_str(), out.detail.as_str()))
            .collect();
        let missing = (CANDLE_DAY, DayStatus::NoData.name(), NO_CASH);
        assert_eq!(named, [missing], "{prefer:?}");
        let walked = [(CANDLE_DAY, None), (SECOND_DAY, Some(DataSource::Archive))];
        assert_eq!(sources(folder.path()), walked, "{prefer:?}");
    }
}

#[test]
fn a_minutes_run_names_the_days_it_leaves_out_and_never_reads_the_archive_s() {
    let document = read_only(&opening_at_0915());
    let root = holding(&[FUTURES]);
    let second = root.path().join(EQUITY.replace("10-29", "10-30"));
    fs::create_dir_all(second.parent().unwrap()).unwrap();
    fs::copy(sids().join(EQUITY), second).unwrap();
    let bench = StockBench::both_days().on_candles_of(root.path());
    let (folder, result) = bench.on_candles_over(&document, (CANDLE_DAY, SECOND_DAY));
    let summary = result.unwrap();
    assert_eq!((summary.days_total, summary.days_traded), (2, 0));
    let named: Vec<(Date, &str)> = summary
        .left_out
        .iter()
        .map(|out| (out.date, out.status.as_str()))
        .collect();
    let missing = (CANDLE_DAY, DayStatus::NoData.name());
    assert_eq!(named, [missing, (SECOND_DAY, REFUSED_CANDLE_FILE)]);
    assert_eq!(summary.left_out[0].detail, NO_CASH);
    let unread = [CANDLE_DAY, SECOND_DAY].map(|day| (day, None));
    assert_eq!(sources(folder.path()), unread);
    assert!(fills_of(folder.path()).is_empty());
}

const REFUSED: &str = "STOCKS/2026-10-29.bin.zst is refused: the header's trading_date is 2026-10-30, the path says 2026-10-29";

fn with_a_refused_day() -> StockBench {
    StockBench::both_days().holding_on(CANDLE_DAY, &StockBench::archived(SECOND_DAY))
}

#[test]
fn a_seconds_first_stock_run_takes_candles_on_a_day_whose_stocks_file_is_refused() {
    let document = read_only(&opening_at_0915());
    let range = (CANDLE_DAY, SECOND_DAY);
    let bench = with_a_refused_day();
    let (folder, result) = bench.hybrid(&document, range, Prefer::Seconds);
    let summary = result.unwrap();
    assert!(summary.left_out.is_empty(), "{:?}", summary.left_out);
    let walked = [
        (CANDLE_DAY, Some(DataSource::Candles)),
        (SECOND_DAY, Some(DataSource::Archive)),
    ];
    assert_eq!(sources(folder.path()), walked);
    let (minutes, ran) = bench.on_candles_over(&document, (CANDLE_DAY, CANDLE_DAY));
    ran.unwrap();
    let candle_fills = fills_of(minutes.path());
    assert_eq!(candle_fills.len(), 4);
    assert_eq!(fills_of(folder.path())[..4], candle_fills);
    let said = format!(
        "the archive's day 2026-10-29 is left out (no_data: {REFUSED}), so it runs on FYERS candles (PRJ-17: seconds first)"
    );
    let named = fallbacks(folder.path());
    assert_eq!(named.len(), 1, "{named:?}");
    assert_eq!(named[0].0, CANDLE_DAY);
    assert!(named[0].1.contains(&said), "{}", named[0].1);
}

#[test]
fn a_refused_stocks_day_no_candle_holds_is_left_out_naming_its_refusal() {
    let document = read_only(&opening_at_0915());
    let empty = tempfile::tempdir().unwrap();
    let bench = with_a_refused_day().on_candles_of(empty.path());
    let range = (CANDLE_DAY, SECOND_DAY);
    let mut runs = vec![bench.per_second(&document, range)];
    runs.extend(Prefer::ALL.map(|prefer| bench.hybrid(&document, range, prefer)));
    for (folder, result) in runs {
        let summary = result.unwrap();
        let named: Vec<(Date, &str)> = summary
            .left_out
            .iter()
            .map(|out| (out.date, out.detail.as_str()))
            .collect();
        assert_eq!(named, [(CANDLE_DAY, REFUSED)]);
        let walked = [(CANDLE_DAY, None), (SECOND_DAY, Some(DataSource::Archive))];
        assert_eq!(sources(folder.path()), walked);
    }
}

#[test]
fn a_seconds_run_never_takes_the_candles_day_in_place_of_a_refused_one() {
    let document = read_only(&opening_at_0915());
    let bench = with_a_refused_day();
    let (folder, result) = bench.per_second(&document, (CANDLE_DAY, SECOND_DAY));
    assert_eq!(result.unwrap().left_out[0].detail, REFUSED);
    let walked = [(CANDLE_DAY, None), (SECOND_DAY, Some(DataSource::Archive))];
    assert_eq!(sources(folder.path()), walked);
}

#[test]
fn a_half_written_stocks_file_gives_its_day_to_the_candles_as_an_index_s_leaves_its_day_out() {
    let whole = StockBench::archived(CANDLE_DAY);
    let raw = zstd::decode_all(whole.as_slice()).unwrap();
    let packed = |bytes: &[u8]| zstd::encode_all(bytes, 1).unwrap();
    for (bytes, why) in [
        (packed(&raw[..40]), "the file has no header record"),
        (packed(&[]), "the file has no header record"),
        (Vec::new(), "the file could not be read: incomplete frame"),
        (
            whole[..60].to_vec(),
            "the file could not be read: incomplete frame",
        ),
    ] {
        let bench = StockBench::both_days().holding_on(CANDLE_DAY, &bytes);
        let document = read_only(&opening_at_0915());
        let range = (CANDLE_DAY, SECOND_DAY);
        let (folder, result) = bench.hybrid(&document, range, Prefer::Seconds);
        assert!(result.unwrap().left_out.is_empty());
        let walked = [DataSource::Candles, DataSource::Archive].map(Some);
        let from: Vec<_> = sources(folder.path()).iter().map(|day| day.1).collect();
        assert_eq!(from, walked);
        let named = fallbacks(folder.path());
        let refused = format!("STOCKS/2026-10-29.bin.zst is refused: {why}");
        assert!(named[0].1.contains(&refused), "{}", named[0].1);

        let archive = copied(&fixtures().join("examples"));
        let day = archive.path().join("INDICES/NIFTY/2026-10-23.bin.zst");
        fs::write(day, &bytes).unwrap();
        let bench = HybridBench::new().on_archive_of(archive.path());
        let document = read_only(&put_credit());
        let (_folder, result) = bench.run(&document, hybrid_fields(MONDAY, LAST_SECOND_DAY));
        let left: Vec<String> = result
            .unwrap()
            .left_out
            .into_iter()
            .map(|out| out.detail)
            .collect();
        let refused = format!("INDICES/NIFTY/2026-10-23.bin.zst is refused: {why}");
        assert_eq!(left, [refused]);
    }
}

fn cut_past_its_header(whole: &[u8]) -> Vec<u8> {
    let raw = zstd::decode_all(whole).unwrap();
    let first = 4 + u32::from_le_bytes(raw[..4].try_into().unwrap()) as usize;
    let rest = zstd::encode_all(&raw[first..], 1).unwrap();
    let header = zstd::encode_all(&raw[..first], 1).unwrap();
    [&header, &rest[..rest.len() - 9]].concat()
}

type Damage<'a> = (&'static str, &'a dyn Fn(&Path));

#[test]
fn a_stocks_file_the_disk_refuses_or_that_is_no_day_fails_the_run_and_never_takes_the_candles() {
    let document = read_only(&opening_at_0915());
    let whole = StockBench::archived(CANDLE_DAY);
    let damages: [Damage<'_>; 3] = [
        ("Unknown frame descriptor", &|file| {
            fs::write(file, b"not a day").unwrap();
        }),
        ("incomplete frame", &|file| {
            fs::write(file, cut_past_its_header(&whole)).unwrap();
        }),
        ("Input/output error", &|file| {
            fs::remove_file(file).unwrap();
            symlink("/proc/self/mem", file).unwrap();
        }),
    ];
    for (why, damage) in damages {
        let bench = StockBench::both_days();
        bench.damaged(CANDLE_DAY, damage);
        let range = (CANDLE_DAY, SECOND_DAY);
        let (_folder, result) = bench.hybrid(&document, range, Prefer::Seconds);
        let failed = matches!(&result, Err(RunError::DayFailed { date, cause }) if *date == CANDLE_DAY && cause.contains(why));
        assert!(failed, "{why}: {result:?}");
    }
}

#[test]
fn an_index_s_file_the_disk_refuses_fails_the_hybrid_run_and_never_takes_the_candles() {
    let archive = copied(&fixtures().join("examples"));
    let day = archive.path().join("INDICES/NIFTY/2026-10-23.bin.zst");
    fs::remove_file(&day).unwrap();
    symlink("/proc/self/mem", &day).unwrap();
    let bench = HybridBench::new().on_archive_of(archive.path());
    let document = read_only(&put_credit());
    for prefer in Prefer::ALL {
        let asked = hybrid_fields(MONDAY, LAST_SECOND_DAY);
        let (_folder, result) = bench.run_first(&document, asked, prefer);
        let failed = matches!(&result, Err(RunError::DayFailed { date, cause }) if date.day() == 23 && cause.contains("Input/output error"));
        assert!(failed, "{prefer:?}: {result:?}");
    }
}

#[test]
fn a_minutes_first_run_never_reads_the_archive_s_broken_day_its_candles_hold() {
    let archive = copied(&fixtures().join("examples"));
    let seam = Date::from_calendar_date(2026, time::Month::October, 16).unwrap();
    let day = archive.path().join(format!("INDICES/NIFTY/{seam}.bin.zst"));
    symlink("/proc/self/mem", day).unwrap();
    let bench = HybridBench::over(hybrid_seam()).on_archive_of(archive.path());
    let document = read_only(&put_credit());
    let asked = hybrid_fields(seam, seam);
    let (folder, result) = bench.run_first(&document, asked, Prefer::Minutes);
    assert!(result.unwrap().left_out.is_empty());
    let from: Vec<_> = sources(folder.path()).iter().map(|day| day.1).collect();
    assert_eq!(from, [Some(DataSource::Candles)]);
    let (_folder, result) = bench.run_first(&document, asked, Prefer::Seconds);
    assert!(
        matches!(result, Err(RunError::DayFailed { .. })),
        "{result:?}"
    );
}
