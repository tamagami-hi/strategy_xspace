use super::*;
use crate::archive::layout::{MatrixKind, matrix_day_files};
use crate::archive::matrix::scan::{MatrixDayScan, scan_matrix_day};
use crate::archive::support::fixtures;
use crate::store::manifest::tests::{artifact_files, facts, ok};
use crate::store::manifest::{SourceManifest, grid_digest};
use crate::store::transcode::TranscodeError;
use crate::store::transcode_matrix::lots_of;
use time::macros::date;

const LIMIT: usize = 1024 * 1024;

fn key(text: &str) -> InstrumentKey {
    InstrumentKey::parse(text).unwrap()
}

fn file(version: u16, entries: &[(&str, u8, u32)], stride: u32, presence: &[u8]) -> Vec<u8> {
    let mut bytes = b"SSPKEYS\0".to_vec();
    bytes.extend(version.to_le_bytes());
    bytes.extend([0, 0]);
    bytes.extend((entries.len() as u32).to_le_bytes());
    bytes.extend(stride.to_le_bytes());
    for (text, flag, lot) in entries {
        bytes.extend((text.len() as u16).to_le_bytes());
        bytes.extend(text.as_bytes());
        bytes.push(*flag);
        bytes.extend(lot.to_le_bytes());
    }
    bytes.extend(presence);
    bytes
}

const NIFTY: (&str, u8, u32) = ("IDX:NSE:NIFTY", 0, 0);
const MM: (&str, u8, u32) = ("EQ:NSE:M&M", 1, 200);

fn refused(bytes: &[u8]) -> GridError {
    read_keys(bytes).unwrap_err()
}

#[test]
fn keys_file_round_trips() {
    let (mut grid, provenance, _) = facts("2026-10-29");
    grid.lots[0] = Some(75);
    grid.lots[3] = Some(0);
    let manifest = ok(SourceManifest::new(
        &grid,
        provenance,
        artifact_files(),
        grid.len() as u64,
    ));
    let (bytes, times, keys) = (
        grid.grid_bytes().unwrap(),
        grid.time_bytes().unwrap(),
        grid.key_bytes().unwrap(),
    );
    assert_eq!(&keys[..12], b"SSPKEYS\0\x02\0\0\0");
    let read = SourceGrid::read(
        grid.source(),
        grid.date(),
        &manifest,
        [&bytes, &times, &keys],
        LIMIT,
    )
    .unwrap();
    assert_eq!(read.keys(), grid.keys());
    assert_eq!(read.keys().key(0), Some(key("IDX:NSE:NIFTY")));
    assert_eq!(read.lots, grid.lots);
    assert_eq!(
        (read.lot(0), read.lot(1), read.lot(3)),
        (Some(75), None, Some(0))
    );
    assert_eq!(read.presence, grid.presence);
    assert_eq!(grid_digest(&read), manifest.grid_sha256);
    let written = file(2, &[NIFTY, MM], 1, &[0b1, 0b10]);
    let (keys, lots, presence) = read_keys(&written).unwrap();
    assert_eq!(keys.keys(), [key("IDX:NSE:NIFTY"), key("EQ:NSE:M&M")]);
    assert_eq!(lots, [None, Some(200)]);
    assert_eq!(presence, [0b1, 0b10]);
}

#[test]
fn unparsable_key_text_is_refused() {
    let error = refused(&file(2, &[NIFTY, ("OPT:NFO:NIFTY:soon", 0, 0)], 1, &[1, 1]));
    assert_eq!(error.kind(), "key");
    assert!(matches!(error, GridError::Key(_)), "{error:?}");
}

#[test]
fn repeated_key_text_is_refused() {
    let error = refused(&file(2, &[NIFTY, MM, NIFTY], 1, &[1, 1, 1]));
    assert_eq!(error.kind(), "day_keys");
    assert!(error.to_string().contains("IDX:NSE:NIFTY appears twice"));
}

#[test]
fn a_lot_flag_other_than_0_or_1_is_refused() {
    for entry in [("EQ:NSE:M&M", 2, 200), ("EQ:NSE:M&M", 0, 200)] {
        let error = refused(&file(2, &[NIFTY, entry], 1, &[1, 1]));
        assert_eq!(error, GridError::Block(Error::Header));
    }
}

#[test]
fn trailing_bytes_are_refused() {
    let mut bytes = file(2, &[NIFTY, MM], 1, &[1, 1]);
    bytes.push(0);
    assert_eq!(refused(&bytes), GridError::Block(Error::Length));
    let short = file(2, &[NIFTY, MM], 1, &[1]);
    assert_eq!(refused(&short), GridError::Block(Error::Length));
}

#[test]
fn version_one_is_refused() {
    assert_eq!(
        refused(&file(1, &[NIFTY, MM], 1, &[1, 1])),
        GridError::Block(Error::Header)
    );
    let mut foreign = file(2, &[NIFTY], 1, &[1]);
    foreign[3] = b'X';
    assert_eq!(refused(&foreign), GridError::Block(Error::Header));
}

fn stocks() -> MatrixDayScan {
    let files = matrix_day_files(
        &fixtures().join("matrix"),
        MatrixKind::Stocks,
        date!(2026 - 10 - 29),
    )
    .unwrap()
    .unwrap();
    scan_matrix_day(&files)
}

#[test]
fn a_day_whose_segments_give_one_key_different_lots_is_not_transcoded() {
    let scan = stocks();
    let grid = SourceGrid::matrix(&scan, LIMIT).unwrap();
    let lots = lots_of(&scan, &grid).unwrap();
    let mm = grid.keys().slot(&key("EQ:NSE:M&M")).unwrap();
    assert!(lots[mm as usize].is_some());
    let used: Vec<usize> = scan.kept.iter().map(|frame| frame.segment).collect();
    assert!(used.contains(&0) && used.contains(&1), "{used:?}");
    let first = scan.segments[0].header.clone().unwrap();
    let mut changed = scan;
    let second = changed.segments[1].header.as_mut().unwrap();
    let row = second
        .rows
        .iter_mut()
        .find(|row| first.rows.iter().any(|held| held.symbol == row.symbol))
        .unwrap();
    let symbol = row.symbol.clone();
    row.lot_size = row.lot_size.map(|lot| lot + 1);
    let grid = SourceGrid::matrix(&changed, LIMIT).unwrap();
    let error = lots_of(&changed, &grid).unwrap_err();
    assert_eq!(error.kind(), "lot_segments_disagree");
    assert!(
        matches!(
            &error,
            TranscodeError::LotSegmentsDisagree { key: named, date }
                if *named == key(&format!("EQ:NSE:{symbol}")) && *date == date!(2026 - 10 - 29)
        ),
        "{error:?}"
    );
    assert!(error.to_string().contains(&format!("EQ:NSE:{symbol}")));
    assert!(error.to_string().contains("2026-10-29"));
}
