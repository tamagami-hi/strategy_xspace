use super::conditions::condition;
use crate::archive::layout::Underlying;
use crate::archive::support::{Cell, fixtures, header_axis_frame, write_day_file_with};
use crate::backtest::run_source::readable_chain;
use crate::backtest::support::future_reading;
use crate::backtest::support::{Bench, fields};
use crate::candles::support::copied;
use crate::clock::unix_second;
use crate::results::daily::{DAILY_FILE, DailyRow, DayStatus};
use crate::results::fills::{FILLS_FILE, Fill, FillReason};
use crate::results::table::read_table;
use crate::spec::document::Document;
use std::path::Path;
use tempfile::TempDir;
use time::Date;
use time::macros::{date, time};

const DAY: Date = date!(2026 - 10 - 26);
const WINDOW: [&str; 2] = ["09:20:00", "14:20:00"];

struct Ran {
    fills: Vec<Fill>,
    days: Vec<DailyRow>,
    left_out: usize,
}

fn read(folder: &TempDir, left_out: usize) -> Ran {
    Ran {
        fills: read_table(&folder.path().join(FILLS_FILE)).unwrap(),
        days: read_table(&folder.path().join(DAILY_FILE)).unwrap(),
        left_out,
    }
}

fn reading(expr: &str) -> Document {
    let timed = format!("({expr}) and time >= 09:20:00");
    condition(WINDOW, &timed, 1, &[], |_| {})
}

fn ran(bench: &Bench, document: &Document) -> Ran {
    let (folder, summary) = bench.run(document, fields(DAY, DAY));
    let left_out = summary.unwrap().left_out.len();
    read(&folder, left_out)
}

fn entries(ran: &Ran) -> Vec<i64> {
    let entered = ran.fills.iter().filter(|f| f.reason == FillReason::Entry);
    entered.map(|fill| fill.decision_ts).collect()
}

#[test]
fn a_future_read_by_name_reads_the_matrix_on_a_day_that_has_one() {
    let found = ran(&Bench::mixed(), &reading("future(\"current\").ltp > 0"));
    assert_eq!(found.left_out, 0);
    assert!(!entries(&found).is_empty(), "{:?}", found.days);
}

#[test]
fn the_same_read_on_a_day_with_no_matrix_is_unknown_and_the_day_stays_in_the_run() {
    let found = ran(&Bench::examples(), &reading("future(\"current\").ltp > 0"));
    assert_eq!(found.left_out, 0);
    assert_eq!(found.days[0].status, DayStatus::NoTrade);
    assert!(found.fills.is_empty());
}

#[test]
fn an_unknown_future_leaves_the_rest_of_the_expression_to_decide() {
    let bench = Bench::examples();
    let either = ran(&bench, &reading("future(\"current\").ltp > 0 or spot > 0"));
    let spot = ran(&bench, &reading("spot > 0"));
    assert!(!entries(&spot).is_empty());
    assert_eq!(entries(&either), entries(&spot));
}

#[test]
fn a_future_read_through_its_bars_still_needs_its_matrix_as_it_did() {
    let read = "sma(bar(future(\"current\"), \"1m\").close, 2) > 0";
    let found = ran(&Bench::examples(), &reading(read));
    assert_eq!(found.left_out, 1);
    assert_eq!(found.days[0].status, DayStatus::NoData);
}

#[test]
fn a_chain_read_by_name_never_reads_an_untrusted_axis_unless_the_run_asked() {
    let archive = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures/archive");
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let schema_one = date!(2026 - 08 - 27);
    let trusted = date!(2026 - 09 - 01);
    let absent = date!(2026 - 09 - 02);
    assert!(!readable_chain(&archive, nifty, schema_one, false));
    assert!(readable_chain(&archive, nifty, schema_one, true));
    assert!(readable_chain(&archive, nifty, trusted, false));
    assert!(!readable_chain(&archive, nifty, absent, true));
}

fn untrusted_nifty_day(archive: &Path, date: Date) {
    let strikes = [2_400_000, 2_405_000];
    let cell = |ltp| Cell {
        ltp,
        volume: 1,
        ..Cell::default()
    };
    let frames: Vec<Vec<u8>> = (0..9)
        .map(|second| {
            let at = unix_second(date, time!(09:15)) + second;
            let rows: Vec<(i64, Cell, Cell)> = strikes
                .iter()
                .map(|strike| (*strike, cell(10_000), cell(10_000)))
                .collect();
            header_axis_frame(at * 1_000, 2_401_000, &rows)
        })
        .collect();
    let frames: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    let named = ("NIFTY", &*date.to_string(), "2026-11-04");
    write_day_file_with(archive, named, Some(&strikes), &frames);
}

#[test]
fn an_optional_chain_keeps_its_vix_on_a_day_whose_axis_is_untrusted() {
    let day = date!(2026 - 10 - 29);
    let held = copied(&fixtures().join("examples/matrix-runs/regular"));
    untrusted_nifty_day(held.path(), day);
    let nifty = Underlying::from_name("NIFTY").unwrap();
    assert!(!readable_chain(held.path(), nifty, day, false));
    let bench = Bench::written(held).with_nifty_futures();
    let document = future_reading("option(\"atm\", \"CE\") > 0");
    let (folder, summary) = bench.run(&document, fields(day, day));
    summary.unwrap();
    let days: Vec<DailyRow> = read_table(&folder.path().join(DAILY_FILE)).unwrap();
    let row = days.iter().find(|row| row.date == day).unwrap();
    assert_eq!(row.vix_open, Some(1_234), "{days:?}");
    assert_eq!(row.vix_close, Some(1_234));
}
