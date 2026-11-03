use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::matrix::day::{FrameRow, RowLegs};
use crate::archive::support::{Fails, decompressed, fixtures};
use crate::archive::wire::{Wire, array};
use std::io::Cursor;
use std::ops::Range;
use time::macros::date;

const DATE: Date = date!(2026 - 10 - 29);
const EXAMPLE_A: [Column; 5] = [
    Column::Price(PriceField::Ltp),
    Column::Price(PriceField::Bid),
    Column::Price(PriceField::Ask),
    Column::Quantity(QuantityField::BidQty),
    Column::Quantity(QuantityField::AskQty),
];

fn planned(kind: MatrixKind, symbols: &[&str], columns: &[Column]) -> MatrixPlan {
    let files = matrix_files_of_day(&fixtures().join("matrix"), kind, DATE).unwrap();
    let symbols: Vec<String> = symbols.iter().map(|symbol| symbol.to_string()).collect();
    plan_matrix_day(files, &symbols, columns).unwrap()
}

fn formula(
    frames: usize,
    segments: usize,
    symbols: &[&str],
    prices: usize,
    quantities: usize,
) -> usize {
    let rows = symbols.len();
    let names: usize = symbols.iter().map(|symbol| symbol.len()).sum();
    frames * (size_of::<FrameRow>() + rows * LEGS * 8 * (prices + quantities))
        + segments * rows * size_of::<RowLegs>()
        + rows * size_of::<String>()
        + names
        + prices
        + quantities
}

#[test]
fn a_day_holds_the_bytes_its_plan_names_before_its_cells_exist() {
    assert_eq!((size_of::<FrameRow>(), size_of::<RowLegs>()), (16, 16));
    let nifty = planned(MatrixKind::IndexFno, &["NIFTY"], &EXAMPLE_A);
    assert_eq!(nifty.heap_bytes(), 578);
    assert_eq!(nifty.heap_bytes(), formula(3, 1, &["NIFTY"], 3, 2));
    assert_eq!(nifty.build().unwrap().heap_bytes(), 578);
    let symbols = ["ABB", "M&M", "RELIANCE"];
    let stocks = planned(MatrixKind::Stocks, &symbols, &WIRE_ORDER);
    let want = formula(7, 2, &symbols, 7, 8);
    assert_eq!(stocks.heap_bytes(), want);
    assert_eq!(stocks.build().unwrap().heap_bytes(), want);
}

#[test]
fn a_file_that_changed_between_its_two_reads_refuses_the_day() {
    let plan = planned(MatrixKind::Stocks, &["M&M"], &EXAMPLE_A);
    let other = plan.files.segments[1].path.clone();
    let swapped = plan.build_reading(|_| source::open(&other).map(|opened| opened.reader));
    assert_eq!(
        swapped.map(|day| day.len()),
        Err(DayError::FileRefused {
            file: "STOCKS/2026-10-29.bin.zst".to_string(),
            error: crate::archive::error::FileError::Read(
                "it changed between its two reads".to_string()
            ),
        })
    );
    let plan = planned(MatrixKind::Stocks, &["M&M"], &EXAMPLE_A);
    let failing = plan.build_reading(|_| Ok(Fails));
    assert_eq!(
        failing.map(|day| day.len()).map_err(|error| error.kind()),
        Err("file_refused")
    );
}

fn same_length_change(change: impl FnOnce(&mut [u8], &MatrixSegmentScan)) {
    let plan = planned(MatrixKind::Stocks, &["M&M"], &EXAMPLE_A);
    let file = plan.files.segments[0].clone();
    let before = decompressed(&file.path);
    let mut raw = before.clone();
    change(&mut raw, &plan.scan.segments[0]);
    assert_eq!(raw.len(), before.len());
    assert_ne!(raw, before);
    let mut changed = MatrixSegmentScan::empty(&file);
    scan_matrix_stream(
        &mut changed,
        raw.as_slice(),
        MatrixKind::Stocks,
        DATE,
        &mut |_, _, _| {},
    );
    assert_eq!(changed.error, None);
    assert_eq!(changed.entries, plan.scan.segments[0].entries);
    assert_eq!(changed.raw_bytes, plan.scan.segments[0].raw_bytes);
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
            &file,
            "it changed between its two reads".to_string()
        ))
    );
}

fn header_rows(raw: &[u8]) -> Vec<Range<usize>> {
    let end = 4 + u32::from_le_bytes(array(&raw[..4])) as usize;
    let mut wire = Wire::new(&raw[4..end]);
    wire.take(8).unwrap();
    wire.string().unwrap();
    wire.f64().unwrap();
    let count = wire.u64().unwrap();
    (0..count)
        .map(|_| {
            let start = 4 + wire.position();
            wire.string().unwrap();
            wire.string().unwrap();
            wire.u64().unwrap();
            wire.u32().unwrap();
            for _ in 0..wire.u64().unwrap() {
                wire.u64().unwrap();
                wire.string().unwrap();
                wire.u32().unwrap();
            }
            start..4 + wire.position()
        })
        .collect()
}

#[test]
fn a_same_length_matrix_header_reorder_refuses_the_day() {
    same_length_change(|raw, _| {
        let rows = header_rows(raw);
        let reordered: Vec<u8> = raw[rows[1].clone()]
            .iter()
            .chain(&raw[rows[0].clone()])
            .copied()
            .collect();
        raw[rows[0].start..rows[1].end].copy_from_slice(&reordered);
    });
}

#[test]
fn a_same_length_matrix_expiry_change_refuses_the_day() {
    same_length_change(|raw, _| {
        let end = header_rows(raw).last().unwrap().end;
        let at = raw[..end]
            .windows(10)
            .position(|bytes| bytes == b"2026-11-24")
            .unwrap();
        raw[at..at + 10].copy_from_slice(b"2026-11-25");
    });
}

#[test]
fn a_same_length_matrix_captured_price_change_refuses_the_day() {
    same_length_change(|raw, scan| {
        let at = scan.entries[0].offset as usize + 4 + 20 + 8;
        raw[at] ^= 1;
    });
}

#[test]
fn a_same_length_unselected_matrix_cell_change_refuses_the_day() {
    same_length_change(|raw, scan| {
        let frame = scan.entries[0];
        let at = frame.offset as usize + 4 + 20 + 2 * (8 + 8 * frame.width) + 8;
        raw[at] ^= 1;
    });
}

#[test]
fn a_same_length_discarded_matrix_frame_change_refuses_the_day() {
    same_length_change(|raw, scan| {
        let at = scan.entries[2].offset as usize + 4 + 20 + 8;
        raw[at] ^= 1;
    });
}
