use super::stock_tests::{CANDLE_DAY, SECOND_DAY, StockBench, opening_at_0915, sources};
use super::tests::{days_of, fills_of};
use crate::backtest::hybrid::Prefer;
use crate::backtest::input::REFUSED_CANDLE_FILE;
use crate::backtest::ohlc_stock_support::sids;
use crate::backtest::support::read_only;
use crate::backtest::walk::SOURCE_FALLBACK;
use crate::results::daily::{DataSource, DayStatus};
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::table::read_table;
use std::fs;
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
