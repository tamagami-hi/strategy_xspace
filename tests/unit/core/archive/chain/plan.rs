use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{Fails, day, day_files, days, decompressed, manifest_kept_axes};
use crate::archive::wire::{Wire, array};
use serde_json::Value;
use std::io::Cursor;

const EXAMPLE_A: [Column; 5] = [
    Column::Price(PriceField::Ltp),
    Column::Price(PriceField::Bid),
    Column::Price(PriceField::Ask),
    Column::Quantity(QuantityField::BidQty),
    Column::Quantity(QuantityField::AskQty),
];

fn formula(day: &Value, columns: usize) -> usize {
    let axes = manifest_kept_axes(day);
    let frames: usize = axes.iter().map(|axis| 32 + axis.len() * columns * 4).sum();
    let runs: usize = (0..axes.len())
        .filter(|&k| k == 0 || axes[k] != axes[k - 1])
        .map(|k| 8 + 8 * axes[k].len())
        .sum();
    frames + runs
}

#[test]
fn every_day_holds_the_bytes_the_formula_gives_and_its_plan_says_so_first() {
    let none: [Column; 0] = [];
    for day in days().iter().filter(|d| d["day_error"].is_null()) {
        let label = format!("{} {}", day["root"], day["date"]);
        for (columns, stored) in [(&none[..], 0), (&EXAMPLE_A[..], 10), (&WIRE_ORDER[..], 30)] {
            let plan = plan_day(day_files(day), columns).unwrap();
            let planned = plan.heap_bytes();
            let built = plan.build().unwrap();
            assert_eq!(built.heap_bytes(), formula(day, stored), "{label} {stored}");
            assert_eq!(planned, built.heap_bytes(), "{label} {stored}");
        }
    }
    let nifty = plan_day(day_files(day("archive", "NIFTY", "2026-10-29")), &EXAMPLE_A).unwrap();
    assert_eq!(nifty.heap_bytes(), 3 * (32 + 101 * 10 * 4) + 8 + 8 * 101);
}

#[test]
fn a_file_that_differs_on_its_second_read_refuses_the_day() {
    let files = day_files(day("archive", "NIFTY", "2026-09-01"));
    let path = files.segments[0].path.clone();
    let raw = decompressed(&path);
    let detail = |result: Result<DayColumns, DayError>| match result {
        Err(DayError::FileRefused { error, .. }) => Some(error.to_string()),
        _ => None,
    };
    let shorter = plan_day(files.clone(), &EXAMPLE_A).unwrap();
    let half = raw[..raw.len() / 2].to_vec();
    let found = detail(shorter.build_reading(|_| Ok(Cursor::new(half.clone()))));
    let changed = "the file could not be read: it changed between its two reads";
    assert_eq!(found.as_deref(), Some(changed));
    let failing = plan_day(files.clone(), &EXAMPLE_A).unwrap();
    let found = detail(failing.build_reading(|_| Ok(Cursor::new(raw.clone()).chain(Fails))));
    assert_eq!(
        found.as_deref(),
        Some("the file could not be read: incomplete frame")
    );
    let gone = plan_day(files, &EXAMPLE_A).unwrap();
    let found =
        detail(gone.build_reading(|_| -> io::Result<Cursor<Vec<u8>>> {
            Err(io::Error::other("vanished"))
        }));
    assert_eq!(
        found.as_deref(),
        Some("the file could not be read: vanished")
    );
}

fn same_length_change(date: &str, change: impl FnOnce(&mut [u8], &SegmentScan)) {
    let files = day_files(day("archive", "NIFTY", date));
    let plan = plan_day(files.clone(), &EXAMPLE_A).unwrap();
    let file = &files.segments[0];
    let before = decompressed(&file.path);
    let mut raw = before.clone();
    change(&mut raw, &plan.axes.scan().segments[0]);
    assert_eq!(raw.len(), before.len());
    assert_ne!(raw, before);
    let mut changed = SegmentScan::empty(file);
    scan_stream_with(
        &mut changed,
        raw.as_slice(),
        files.underlying,
        files.date,
        &mut |_, _, _| {},
    );
    assert_eq!(changed.error, None);
    assert_eq!(changed.entries, plan.axes.scan().segments[0].entries);
    assert_eq!(changed.raw_bytes, plan.axes.scan().segments[0].raw_bytes);
    let result = plan.build_reading(|opened| {
        Ok(Cursor::new(if opened.relative == file.relative {
            raw.clone()
        } else {
            decompressed(&opened.path)
        }))
    });
    assert_eq!(
        result.map(|day| day.len()),
        Err(refused(
            file,
            "it changed between its two reads".to_string()
        ))
    );
}

#[test]
fn a_same_length_chain_header_axis_change_refuses_the_day() {
    same_length_change("2026-08-27", |raw, _| {
        let end = 4 + u32::from_le_bytes(array(&raw[..4])) as usize;
        let mut wire = Wire::new(&raw[4..end]);
        wire.take(8).unwrap();
        for _ in 0..3 {
            wire.string().unwrap();
        }
        wire.f64().unwrap();
        wire.u64().unwrap();
        let at = 4 + wire.position();
        let strike = i64::from_le_bytes(array(&raw[at..at + 8]));
        raw[at..at + 8].copy_from_slice(&(strike - 1).to_le_bytes());
    });
}

#[test]
fn a_same_length_chain_frame_axis_change_refuses_the_day() {
    same_length_change("2026-09-01", |raw, scan| {
        let frame = scan.entries[0];
        let at = frame.offset as usize + 4 + 36 + 15 * (8 + 8 * frame.width) + 8;
        let strike = i64::from_le_bytes(array(&raw[at..at + 8]));
        raw[at..at + 8].copy_from_slice(&(strike - 1).to_le_bytes());
    });
}

#[test]
fn a_same_length_chain_expiry_change_refuses_the_day() {
    same_length_change("2026-10-29", |raw, _| {
        let end = 4 + u32::from_le_bytes(array(&raw[..4])) as usize;
        let at = raw[..end]
            .windows(10)
            .position(|bytes| bytes == b"2026-11-03")
            .unwrap();
        raw[at..at + 10].copy_from_slice(b"2026-11-04");
    });
}

#[test]
fn a_same_length_chain_captured_spot_change_refuses_the_day() {
    same_length_change("2026-09-01", |raw, scan| {
        let at = scan.entries[0].offset as usize + 4 + 20;
        raw[at] ^= 1;
    });
}

#[test]
fn a_same_length_chain_captured_price_change_refuses_the_day() {
    same_length_change("2026-09-01", |raw, scan| {
        let at = scan.entries[0].offset as usize + 4 + 36 + 8;
        raw[at] ^= 1;
    });
}

#[test]
fn a_same_length_unselected_chain_cell_change_refuses_the_day() {
    same_length_change("2026-09-01", |raw, scan| {
        let frame = scan.entries[0];
        let at = frame.offset as usize + 4 + 36 + 8 + 8 * frame.width + 8;
        raw[at] ^= 1;
    });
}

#[test]
fn a_same_length_discarded_chain_frame_change_refuses_the_day() {
    same_length_change("2026-09-01", |raw, scan| {
        let at = scan.entries[1].offset as usize + 4 + 20;
        raw[at] ^= 1;
    });
}
