use super::part::{Given, RECORD_FILE, SmileDays, SmileRecord, sources};
use super::table::SMILE_FILE;
use super::*;
use crate::backtest::record::{ANALYSIS_DIR, BASE_VIEW};
use crate::backtest::support::{Bench, example, fields, files_in, sessions};
use crate::exposure::step::{Place, read_market};
use crate::exposure::stored::StoredView;
use crate::exposure::support::{base_of, rates};
use crate::results::ResultsError;
use crate::results::json::read_json;
use crate::results::table::{Columns, Table, read_table, strings, write_table};
use crate::results::view::{VIEW_DIR, ViewDay};
use crate::tables::{RiskFreeRateRow, SessionRow};
use arrow::array::ArrayRef;
use arrow::datatypes::Field;
use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use time::macros::date;

const REWRITE: &str = "SSP_WRITE_WORKER_FIXTURES";
const STOCK: &str = "RELIANCE";

fn run() -> (Bench, tempfile::TempDir) {
    let bench = Bench::examples();
    let (folder, summary) = bench.run(
        &example(),
        fields(date!(2026 - 10 - 26), date!(2026 - 10 - 28)),
    );
    summary.unwrap();
    (bench, folder)
}

fn stepped(
    folder: &Path,
    archive: &Path,
    underlying: &str,
    days: &[ViewDay],
    rates: &[RiskFreeRateRow],
    sessions: &[SessionRow],
) -> (Vec<Row>, SmileRecord, tempfile::TempDir) {
    let out = tempfile::tempdir().unwrap();
    let view = folder.join(ANALYSIS_DIR).join(BASE_VIEW).join(VIEW_DIR);
    let part = SmileDays::new(Given {
        view: BASE_VIEW,
        underlying,
        days,
        rates,
        sessions,
    });
    let place = Place {
        view: &view,
        output: out.path(),
        sources: sources(underlying, archive),
        store: None,
        minutes: None,
    };
    read_market(part, place, &mut |_, _| {}, &AtomicBool::new(false)).unwrap();
    let written = out.path().join(VIEW_DIR);
    let rows = read_table(&written.join(SMILE_FILE)).unwrap();
    let record = read_json(&written.join(RECORD_FILE)).unwrap();
    (rows, record, out)
}

fn kept_of(stored: &StoredView) -> Vec<Date> {
    let kept = stored.days.iter().filter(|day| day.kept);
    let days = kept.filter(|day| !day.day.status.is_gap());
    days.map(|day| day.day.date).collect()
}

fn rows_of(rows: &[Row], date: Date) -> Vec<Row> {
    rows.iter()
        .filter(|row| row.date == date)
        .copied()
        .collect()
}

#[test]
fn a_step_gives_each_kept_day_its_moments_and_leaves_the_run_alone() {
    let (bench, folder) = run();
    let stored = base_of(folder.path());
    let before = files_in(folder.path());
    let (rate_rows, session_rows) = (rates(), sessions());
    let (rows, record, out) = stepped(
        folder.path(),
        &bench.archive,
        &stored.underlying,
        &stored.days,
        &rate_rows,
        &session_rows,
    );
    assert_eq!(files_in(folder.path()), before);
    let kept = kept_of(&stored);
    assert!(!kept.is_empty());
    for day in stored.days.iter().filter(|day| day.kept) {
        let found = rows_of(&rows, day.day.date);
        let entered = day.day.first_entry_ts.is_some();
        assert_eq!(found.len(), if entered { 3 } else { 2 }, "{}", day.day.date);
        if entered {
            assert_eq!(found[1].moment, Moment::Entry);
            let second = |ts: Option<i64>| ts.map(|ms| ms / 1000);
            assert_eq!(second(found[1].ts), second(day.day.first_entry_ts));
        }
    }
    assert!(record.has_chain);
    assert_eq!(record.days_kept as usize, kept.len());
    let mut names = files_in(&out.path().join(VIEW_DIR));
    names.sort();
    let mut want = vec![
        RECORD_FILE,
        SMILE_FILE,
        "daily.parquet",
        "trades.parquet",
        "view.json",
    ];
    want.sort();
    assert_eq!(names, want);
}

#[test]
fn a_day_the_view_dropped_is_not_opened_and_has_no_row() {
    let (bench, folder) = run();
    let stored = base_of(folder.path());
    let dropped = kept_of(&stored)[0];
    let days: Vec<ViewDay> = stored
        .days
        .iter()
        .cloned()
        .map(|day| ViewDay {
            kept: day.kept && day.day.date != dropped,
            ..day
        })
        .collect();
    let (rate_rows, session_rows) = (rates(), sessions());
    let (rows, record, _out) = stepped(
        folder.path(),
        &bench.archive,
        &stored.underlying,
        &days,
        &rate_rows,
        &session_rows,
    );
    assert!(rows_of(&rows, dropped).is_empty());
    assert_eq!(record.days_kept as usize, kept_of(&stored).len() - 1);
}

#[test]
fn a_kept_day_that_cannot_be_opened_says_so_in_each_of_its_moments() {
    let (_bench, folder) = run();
    let stored = base_of(folder.path());
    let empty = tempfile::tempdir().unwrap();
    let (rate_rows, session_rows) = (rates(), sessions());
    let (rows, _, _out) = stepped(
        folder.path(),
        empty.path(),
        &stored.underlying,
        &stored.days,
        &rate_rows,
        &session_rows,
    );
    assert!(!rows.is_empty());
    assert!(
        rows.iter()
            .all(|row| row.unknown == Some(Reason::NoMarketData) && row.ts.is_none()),
        "{rows:?}"
    );
}

#[test]
fn the_record_names_the_admin_row_the_rows_read_and_no_row_in_force_reads_no_rate() {
    let (bench, folder) = run();
    let stored = base_of(folder.path());
    let (rate_rows, session_rows) = (rates(), sessions());
    let (rows, record, _out) = stepped(
        folder.path(),
        &bench.archive,
        &stored.underlying,
        &stored.days,
        &rate_rows,
        &session_rows,
    );
    let used = rows.iter().filter_map(|row| row.risk_free_rate_id);
    let used: std::collections::BTreeSet<i64> = used.collect();
    assert!(!used.is_empty());
    let named = record.risk_free_rates.iter().map(|rate| rate.id);
    assert_eq!(named.collect::<std::collections::BTreeSet<i64>>(), used);
    let (rows, record, _out) = stepped(
        folder.path(),
        &bench.archive,
        &stored.underlying,
        &stored.days,
        &[],
        &session_rows,
    );
    assert!(rows.iter().all(|row| row.unknown == Some(Reason::NoRate)));
    assert!(record.risk_free_rates.is_empty());
}

#[test]
fn a_stock_has_no_chain_so_nothing_is_opened_and_the_record_says_so() {
    let (bench, folder) = run();
    let stored = base_of(folder.path());
    let (rate_rows, session_rows) = (rates(), sessions());
    let (rows, record, _out) = stepped(
        folder.path(),
        &bench.archive,
        STOCK,
        &stored.days,
        &rate_rows,
        &session_rows,
    );
    assert!(rows.is_empty());
    assert!(!record.has_chain);
    assert!(sources(STOCK, &bench.archive).chain.is_none());
}

#[test]
fn only_a_chain_s_bid_and_ask_are_opened_and_no_matrix() {
    let archive = Path::new("archive");
    let found = sources("NIFTY", archive);
    let chain = found.chain.unwrap();
    assert_eq!(chain.columns.len(), 2);
    assert!(found.matrices.is_empty());
}

fn every_reason() -> Vec<Row> {
    Reason::ALL
        .iter()
        .enumerate()
        .map(|(at, reason)| Row {
            moment: Moment::ALL[at % Moment::ALL.len()],
            ..Row::unread(date!(2026 - 10 - 28), Moment::Open, None, Some(*reason))
        })
        .collect()
}

fn known_row() -> Row {
    Row {
        ts: Some(1_793_000_000_000),
        forward_paise: Some(2_456_706.5),
        years: Some(0.0171),
        risk_free_rate_id: Some(7),
        iv_atm: Some(0.13),
        iv_call_25: Some(0.1239),
        iv_put_25: Some(0.1407),
        risk_reversal: Some(-0.0168),
        butterfly: Some(0.0023),
        slope: Some(-0.0124),
        slope_strikes: Some(14),
        ..Row::unread(date!(2026 - 10 - 28), Moment::Entry, None, None)
    }
}

#[test]
fn rows_read_back_as_written_with_every_moment_and_reason() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(SMILE_FILE);
    let rows = [every_reason(), vec![known_row()]].concat();
    write_table(&path, &rows).unwrap();
    let read: Vec<Row> = read_table(&path).unwrap();
    assert_eq!(read, rows);
}

struct Misspelled;

const MOMENT_COLUMN: usize = 1;
const UNKNOWN_COLUMN: usize = 13;

fn misspelled(column: usize, name: &str) -> Vec<ArrayRef> {
    let mut columns = Row::columns(&[known_row()]).unwrap();
    columns[column] = strings([name]);
    columns
}

impl Table for Misspelled {
    fn fields() -> Vec<Field> {
        Row::fields()
    }

    fn columns(_: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        Ok(misspelled(MOMENT_COLUMN, "midday"))
    }

    fn rows(_: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        Ok(Vec::new())
    }
}

struct Unnamed;

impl Table for Unnamed {
    fn fields() -> Vec<Field> {
        Row::fields()
    }

    fn columns(_: &[Self]) -> Result<Vec<ArrayRef>, ResultsError> {
        Ok(misspelled(UNKNOWN_COLUMN, "no_idea"))
    }

    fn rows(_: &mut Columns<'_>) -> Result<Vec<Self>, ResultsError> {
        Ok(Vec::new())
    }
}

#[test]
fn a_moment_or_reason_no_row_can_hold_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(SMILE_FILE);
    write_table(&path, &[Misspelled]).unwrap();
    let refused = read_table::<Row>(&path).unwrap_err();
    assert!(refused.to_string().contains("midday"), "{refused}");
    write_table(&path, &[Unnamed]).unwrap();
    let refused = read_table::<Row>(&path).unwrap_err();
    assert!(refused.to_string().contains("no_idea"), "{refused}");
}

fn worker_fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/python/fixtures/smile")
}

#[test]
fn the_rows_the_worker_s_tests_read_are_what_this_crate_writes() {
    let rows = [vec![known_row()], every_reason()].concat();
    let path = worker_fixture().join(SMILE_FILE);
    if std::env::var_os(REWRITE).is_some() {
        write_table(&path, &rows).unwrap();
    }
    let read: Vec<Row> = read_table(&path).unwrap();
    assert_eq!(read, rows);
}
