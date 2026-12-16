use crate::archive::layout::{list_chain_days, parse_date};
use crate::archive::support::fixtures;
use crate::catalogue::matrix::MatrixDays;
use crate::scan::archive::{list_archive, scan_where};
use crate::scan::{ScanIndex, ScanRecord, Scanned, SourceDay, source_of};
use std::path::Path;
use time::Date;

pub fn records(archive: &Path) -> Vec<ScanRecord> {
    let listing = list_archive(archive).unwrap();
    let sources = listing.by_date.values().flatten();
    sources.map(|source| source.scan()).collect()
}

pub fn scan_index(archive: &Path) -> ScanIndex {
    let mut index = ScanIndex::default();
    for record in records(archive) {
        index.insert(&record);
    }
    index
}

pub fn scanned(archive: &Path) -> (ScanIndex, MatrixDays) {
    let Scanned { index, matrix } = scan_where(&list_archive(archive).unwrap(), |_| true);
    (index, matrix)
}

pub fn accepted_days(archive: &Path) -> Vec<SourceDay> {
    let scans = scan_index(archive);
    let listing = list_chain_days(archive, None).unwrap();
    let accepted = listing
        .days
        .into_iter()
        .filter(|day| scans.accepted(day.date, &source_of(day.underlying)));
    accepted
        .map(|day| SourceDay {
            underlying: day.underlying,
            date: day.date,
        })
        .collect()
}

pub struct FrozenKey {
    pub date: Date,
    pub source: String,
    pub key: String,
    pub kite_token: Option<u64>,
    pub lot: Option<u32>,
}

fn frozen_lines(name: &str) -> Vec<Vec<String>> {
    let path = fixtures().join("keys").join(name);
    let text = std::fs::read_to_string(&path).unwrap();
    let lines = text
        .lines()
        .map(|line| line.split('\t').map(str::to_string));
    lines.map(Iterator::collect).collect()
}

fn optional<T: std::str::FromStr>(text: &str) -> Option<T> {
    (text != "-").then(|| text.parse().ok().unwrap())
}

pub fn frozen_keys() -> Vec<FrozenKey> {
    let rows = frozen_lines("day_keys.txt").into_iter();
    rows.map(|row| FrozenKey {
        date: parse_date(&row[0]).unwrap(),
        source: row[1].clone(),
        key: row[2].clone(),
        kite_token: optional(&row[3]),
        lot: optional(&row[4]),
    })
    .collect()
}

pub fn frozen_day_keys(source: &str, date: Date) -> Vec<String> {
    let held = frozen_keys().into_iter();
    let mut keys: Vec<String> = held
        .filter(|held| held.source == source && held.date == date)
        .map(|held| held.key)
        .collect();
    assert!(!keys.is_empty(), "day_keys.txt has no {source} {date}");
    keys.sort();
    keys
}

pub struct FrozenRecord {
    pub date: Date,
    pub source: String,
    pub schema_version: u32,
    pub frames: u64,
    pub duplicates: u64,
    pub refused_frames: u64,
    pub axis_untrusted: bool,
}

pub fn frozen_records(root: &str) -> Vec<FrozenRecord> {
    let rows = frozen_lines("day_records.txt").into_iter();
    rows.filter(|row| row[0] == root)
        .map(|row| FrozenRecord {
            date: parse_date(&row[1]).unwrap(),
            source: row[2].clone(),
            schema_version: row[3].parse().unwrap(),
            frames: row[4].parse().unwrap(),
            duplicates: row[5].parse().unwrap(),
            refused_frames: row[6].parse().unwrap(),
            axis_untrusted: row[7].parse().unwrap(),
        })
        .collect()
}
