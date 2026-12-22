use super::*;
use crate::archive::support::{fixture_archive, fixtures, named};
use crate::exchange::Exchange;
use crate::market_table::rows::write_market_days;
use crate::results::table::read_table;
use crate::scan::support::accepted_days;
use crate::tables::Segment;
use std::cell::Cell;
use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;
use tempfile::TempDir;
use time::macros::{date, time};

fn sessions() -> Vec<SessionRow> {
    [Exchange::Nse, Exchange::Bse]
        .into_iter()
        .map(|exchange| SessionRow {
            id: 0,
            exchange,
            segment: Segment::Fo,
            open: time!(09:15),
            close: time!(15:40),
            expiring_index_close: None,
            effective_from: date!(2024 - 10 - 01),
            verified: false,
            on_date: None,
        })
        .collect()
}

fn three_indices() -> TempDir {
    let held = tempfile::tempdir().unwrap();
    let indices = held.path().join("INDICES");
    fs::create_dir_all(&indices).unwrap();
    for name in ["NIFTY", "BANKNIFTY"] {
        symlink(
            fixture_archive().join("INDICES").join(name),
            indices.join(name),
        )
        .unwrap();
    }
    let sensex = fixtures().join("sensex/INDICES/SENSEX");
    symlink(sensex, indices.join("SENSEX")).unwrap();
    held
}

fn days_of(archive: &Path) -> Vec<SourceDay> {
    let mut days = accepted_days(&fixture_archive());
    days.push(SourceDay {
        underlying: named("SENSEX"),
        date: date!(2026 - 10 - 29),
    });
    assert!(archive.join("INDICES/SENSEX/2026-10-29.bin.zst").is_file());
    days
}

fn files_under(data: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut found = Vec::new();
    for folder in ["market/daily", "market/minutes"] {
        let Ok(entries) = fs::read_dir(data.join(folder)) else {
            continue;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            let relative = path.strip_prefix(data).unwrap().to_path_buf();
            found.push((relative, fs::read(&path).unwrap()));
        }
    }
    found.sort();
    found
}

#[test]
fn a_batch_writes_the_files_one_day_at_a_time_writes() {
    let archive = three_indices();
    let days = days_of(archive.path());
    let sessions = sessions();
    let alone = tempfile::tempdir().unwrap();
    for day in &days {
        let one = std::slice::from_ref(day);
        write_market_days(archive.path(), alone.path(), one, &sessions, &[]).unwrap();
    }
    let batched = tempfile::tempdir().unwrap();
    let paths = (archive.path(), batched.path());
    let batch = write_market_dates(paths, &days, (&sessions, &[]), &|| false, CHUNK_DATES);
    assert_eq!(batch.refused, []);
    assert_eq!(batch.rows, 6);
    assert_eq!(batch.merges, 3);
    let written = files_under(batched.path());
    assert_eq!(written.len(), 6);
    assert_eq!(written, files_under(alone.path()));
    let banknifty: Vec<MarketRow> =
        read_table(&market_file(batched.path(), named("BANKNIFTY"))).unwrap();
    assert_eq!(banknifty[0].vix_open, Some(1_235));
}

#[test]
fn a_refused_day_leaves_the_others_written() {
    let archive = three_indices();
    let mut days = days_of(archive.path());
    days.push(SourceDay {
        underlying: named("NIFTY"),
        date: date!(2026 - 08 - 28),
    });
    let data = tempfile::tempdir().unwrap();
    let paths = (archive.path(), data.path());
    let batch = write_market_dates(paths, &days, (&sessions(), &[]), &|| false, CHUNK_DATES);
    let named_refused: Vec<(String, Date)> = batch
        .refused
        .iter()
        .map(|day| (day.underlying.clone(), day.date))
        .collect();
    assert_eq!(
        named_refused,
        [("NIFTY".to_string(), date!(2026 - 08 - 28))]
    );
    assert_eq!(batch.rows, 6);
    let nifty: Vec<MarketRow> = read_table(&market_file(data.path(), named("NIFTY"))).unwrap();
    assert_eq!(nifty.len(), 4);
}

#[test]
fn a_stop_keeps_the_dates_already_read() {
    let archive = three_indices();
    let days = days_of(archive.path());
    let data = tempfile::tempdir().unwrap();
    let asked = Cell::new(0);
    let stop = || {
        asked.set(asked.get() + 1);
        asked.get() > 1
    };
    let paths = (archive.path(), data.path());
    let batch = write_market_dates(paths, &days, (&sessions(), &[]), &stop, CHUNK_DATES);
    assert_eq!(batch.rows, 1);
    let nifty: Vec<MarketRow> = read_table(&market_file(data.path(), named("NIFTY"))).unwrap();
    let dates: Vec<Date> = nifty.iter().map(|row| row.date).collect();
    assert_eq!(dates, [date!(2026 - 08 - 27)]);
    assert!(!market_file(data.path(), named("BANKNIFTY")).exists());
}
