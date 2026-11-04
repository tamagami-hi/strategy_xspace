use super::*;
use crate::archive::chain::axes::scan_day_axes;
use crate::archive::chain::frame::ChainFrame;
use crate::archive::chain::scan::ChainFormat;
use crate::archive::support::{day, day_files};
use std::fs;

#[test]
fn frames_are_read_forward_and_a_frame_behind_the_cursor_reopens_the_segment() {
    let files = day_files(day("archive", "NIFTY", "2026-10-29"));
    let axes = scan_day_axes(&files);
    let scan = &axes.scan().segments[0];
    let format = ChainFormat {
        underlying: files.underlying,
        date: files.date,
    };
    let mut cursor = Cursor::new(&files.segments[0], scan, format);
    let timestamp = |located: Located<'_, _>| {
        ChainFrame::validated(located.payload, located.header, located.entry.width).timestamp_ms()
    };
    let last = scan.entries.len() - 1;
    assert_eq!(
        timestamp(cursor.frame(last).unwrap()),
        scan.entries[last].timestamp_ms
    );
    assert_eq!(
        timestamp(cursor.frame(0).unwrap()),
        scan.entries[0].timestamp_ms
    );
}

#[test]
fn an_entry_that_differs_from_the_plan_or_a_shorter_file_is_refused_as_changed() {
    let copy = tempfile::tempdir().unwrap();
    let files = day_files(day("archive", "NIFTY", "2026-10-29"));
    let axes = scan_day_axes(&files);
    let scan = &axes.scan().segments[0];
    let path = copy.path().join("copy.bin.zst");
    let raw = zstd::decode_all(fs::File::open(&files.segments[0].path).unwrap()).unwrap();
    let second_frame = scan.entries[1].offset as usize;
    fs::write(&path, zstd::encode_all(&raw[..second_frame], 3).unwrap()).unwrap();
    let mut shorter = files.segments[0].clone();
    shorter.path = path;
    let format = |files: &crate::archive::layout::ChainDayFiles| ChainFormat {
        underlying: files.underlying,
        date: files.date,
    };
    let mut cursor = Cursor::new(&shorter, scan, format(&files));
    assert!(cursor.frame(0).is_ok());
    assert_eq!(cursor.frame(1).unwrap_err().kind(), "file_refused");
    let mut planned = scan.clone();
    planned.entries[0].sequence += 1;
    let mut cursor = Cursor::new(&files.segments[0], &planned, format(&files));
    assert_eq!(cursor.frame(0).unwrap_err().kind(), "file_refused");
    let mut cursor = Cursor::new(&files.segments[0], scan, format(&files));
    assert_eq!(
        cursor.frame(scan.entries.len()).unwrap_err().kind(),
        "file_refused"
    );
}
