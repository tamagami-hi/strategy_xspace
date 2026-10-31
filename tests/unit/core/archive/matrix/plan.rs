use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::matrix::day::{FrameRow, RowLegs};
use crate::archive::support::{Fails, fixtures};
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
