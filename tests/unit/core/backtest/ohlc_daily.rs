use crate::backtest::candle::CandleRun;
use crate::backtest::input::{RunError, RunFields};
use crate::backtest::ohlc_support::{
    FRIDAY, MONDAY, OhlcBench, THURSDAY, WEDNESDAY, candles, entering_on, ohlc_fields, run_week,
};
use crate::backtest::support::read_only;
use crate::candles::path::PathOrder;
use crate::exchange::Exchange;
use crate::exposure::holding::date_of;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::spec::document::Document;
use crate::spec::series::BarTimeframe;
use crate::tables::{DayKind, HolidayRow};
use std::fs;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use time::Date;
use time::macros::date;

const TUESDAY: Date = date!(2026 - 07 - 28);
const LAST_FRIDAY: Date = date!(2026 - 07 - 24);
const SHORT: &str = "warm_up_short";

fn from_half_past_nine(condition: &str) -> Document {
    read_only(&entering_on(&format!(
        "time >= 09:30:00 and spot > 0 and {condition}"
    )))
}

struct Read {
    entered: Vec<Date>,
    short: Vec<(Date, String)>,
}

fn read_on(bench: &OhlcBench, root: &Path, document: &Document, fields: RunFields) -> Read {
    let run: CandleRun<'_> = candles(root, PathOrder::Adverse);
    let (folder, result) = bench.run(document, fields, &run);
    result.unwrap();
    let fills: Vec<Fill> = read_table(&folder.path().join(FILLS_FILE)).unwrap();
    let events: Vec<Event> = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    Read {
        entered: fills
            .iter()
            .filter(|fill| fill.reason == FillReason::Entry)
            .map(|fill| date_of(fill.ts as u64 / 1_000).unwrap())
            .collect(),
        short: events
            .into_iter()
            .filter(|event| event.kind == SHORT)
            .map(|event| (event.date, event.detail))
            .collect(),
    }
}

fn read(condition: &str, from: Date, to: Date) -> Read {
    read_on(
        &OhlcBench::new(),
        &run_week(),
        &from_half_past_nine(condition),
        ohlc_fields(from, to),
    )
}

const WIDE: &str = r#"bar(spot, "1d").high - bar(spot, "1d").low > 300"#;
const NARROW: &str = r#"bar(spot, "1d").high - bar(spot, "1d").low < 3"#;

#[test]
fn a_day_reads_the_session_before_it_and_never_its_own() {
    assert_eq!(read(WIDE, MONDAY, FRIDAY).entered, [THURSDAY]);
    assert_eq!(
        read(NARROW, MONDAY, FRIDAY).entered,
        [TUESDAY, WEDNESDAY, FRIDAY]
    );
}

#[test]
fn the_bar_is_the_days_first_open_highest_high_lowest_low_and_last_close() {
    let wednesday = r#"bar(spot, "1d").open == 25000 and bar(spot, "1d").high == 25051.5 and bar(spot, "1d").low == 24749.5 and bar(spot, "1d").close == 24750"#;
    assert_eq!(read(wednesday, MONDAY, FRIDAY).entered, [THURSDAY]);
}

#[test]
fn a_day_answers_the_same_wherever_the_run_starts_and_on_wider_bars() {
    assert_eq!(read(WIDE, THURSDAY, THURSDAY).entered, [THURSDAY]);
    assert_eq!(read(WIDE, THURSDAY, FRIDAY).entered, [THURSDAY]);
    let five = RunFields {
        bar_timeframe: Some(BarTimeframe::M5),
        ..ohlc_fields(MONDAY, FRIDAY)
    };
    let document = from_half_past_nine(WIDE);
    let on_five = read_on(&OhlcBench::new(), &run_week(), &document, five);
    assert_eq!(on_five.entered, [THURSDAY]);
}

#[test]
fn the_daily_volatility_is_written_from_the_closes_before_the_day() {
    let volatility = r#"stdev(ln(bar(spot, "1d").close / bar(spot, "1d").close[1]), 3)"#;
    let step = (100.0f64 / 99.0).ln();
    let (below, above) = (step - 1e-9, step + 1e-9);
    let condition = format!("{volatility} > {below:.12} and {volatility} < {above:.12}");
    let found = read(&condition, MONDAY, FRIDAY);
    assert_eq!(found.entered, [FRIDAY]);
}

#[test]
fn a_day_without_enough_earlier_sessions_reads_unknown_and_says_which_is_missing() {
    let found = read(NARROW, MONDAY, MONDAY);
    assert!(found.entered.is_empty());
    let [(on, why)] = found.short.as_slice() else {
        panic!("{:?}", found.short);
    };
    assert_eq!(*on, MONDAY);
    assert!(why.contains(&LAST_FRIDAY.to_string()), "{why}");
    assert!(
        why.contains("no 1-minute spot candle file for NIFTY"),
        "{why}"
    );
    assert!(read(NARROW, TUESDAY, FRIDAY).short.is_empty());
}

fn holiday(date: Date) -> HolidayRow {
    HolidayRow {
        date,
        exchange: Exchange::Nse,
        kind: DayKind::Holiday,
    }
}

#[test]
fn a_day_the_calendar_calls_a_holiday_is_no_daily_bar() {
    let mut bench = OhlcBench::new();
    bench.holidays = vec![holiday(WEDNESDAY)];
    let fields = ohlc_fields(THURSDAY, THURSDAY);
    let root = run_week();
    let wide = read_on(&bench, &root, &from_half_past_nine(WIDE), fields);
    assert!(wide.entered.is_empty());
    let document = from_half_past_nine(NARROW);
    let narrow = read_on(&bench, &root, &document, fields);
    assert_eq!(narrow.entered, [THURSDAY]);
    assert!(narrow.short.is_empty());
    let on = candles(&root, PathOrder::Adverse);
    let (_folder, result) = bench.run(&document, fields, &on);
    let labels = result.unwrap().metrics.labels;
    let named = labels.iter().filter(|label| label.contains("2026-07-29"));
    assert_eq!(named.count(), 1, "{labels:?}");
}

fn copied(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        match entry.file_type().unwrap().is_dir() {
            true => copied(&entry.path(), &target),
            false => {
                fs::copy(entry.path(), &target).unwrap();
            }
        }
    }
}

fn week_without_wednesdays_spot() -> (TempDir, PathBuf) {
    let held = tempfile::tempdir().unwrap();
    let root = held.path().join("RUN");
    copied(&run_week(), &root);
    let lost = format!("1MIN/INDEX/NSE/NIFTY/2026/{WEDNESDAY}.bin.zst");
    fs::remove_file(root.join(lost)).unwrap();
    (held, root)
}

#[test]
fn a_session_with_no_file_leaves_the_next_day_unknown_and_is_never_stepped_over() {
    let (_held, root) = week_without_wednesdays_spot();
    let bench = OhlcBench::new();
    let fields = ohlc_fields(THURSDAY, FRIDAY);
    let found = read_on(&bench, &root, &from_half_past_nine(NARROW), fields);
    assert_eq!(found.entered, [FRIDAY]);
    let [(on, why)] = found.short.as_slice() else {
        panic!("{:?}", found.short);
    };
    assert_eq!(*on, THURSDAY);
    assert!(why.contains(&WEDNESDAY.to_string()), "{why}");
}

#[test]
fn a_daily_bar_of_anything_but_the_spot_is_still_refused_on_candles() {
    let bench = OhlcBench::new();
    let root = run_week();
    for series in [r#"option("strike:25000", "CE")"#, r#"straddle("atm")"#] {
        let document = from_half_past_nine(&format!(r#"bar({series}, "1d").close > 0"#));
        let run = candles(&root, PathOrder::Adverse);
        let (_folder, result) = bench.run(&document, ohlc_fields(MONDAY, FRIDAY), &run);
        let refused = result.unwrap_err();
        assert!(!matches!(refused, RunError::Stopped));
        let words = format!("{refused:?}");
        assert!(
            words.contains("on candles a daily bar is an index's spot alone"),
            "{words}"
        );
    }
}
