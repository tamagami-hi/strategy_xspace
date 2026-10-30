use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::chain::day::DayColumns;
use crate::archive::support::{Fails, day, day_files, days, decompressed, manifest_kept_axes};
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
