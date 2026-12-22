use super::*;
use crate::archive::chain::columns::{PriceField, QuantityField, WIRE_ORDER};
use crate::archive::framing::{Framer, Step};
use crate::archive::layout::{MatrixKind, matrix_day_files};
use crate::archive::source::opens::take;
use crate::archive::support::{archive_copy, decompressed, fixtures};
use crate::backtest::input::DAY_BUDGET_BYTES;
use std::path::Path;
use time::Date;
use time::macros::date;

const DATE: Date = date!(2026 - 10 - 29);
const SOME: [Column; 3] = [
    Column::Price(PriceField::Ltp),
    Column::Price(PriceField::Ask),
    Column::Quantity(QuantityField::AskQty),
];

fn files_in(root: &Path, kind: MatrixKind) -> MatrixDayFiles {
    matrix_day_files(root, kind, DATE).unwrap().unwrap()
}

fn named(symbols: &[&str]) -> Vec<String> {
    symbols.iter().map(|symbol| symbol.to_string()).collect()
}

fn two_pass(files: MatrixDayFiles, symbols: &[String], columns: &[Column]) -> (usize, MatrixDay) {
    let plan = plan_matrix_day(files, symbols, columns).unwrap();
    (plan.heap_bytes(), plan.build().unwrap())
}

fn decodes(root: &Path) -> Vec<u32> {
    take(root).values().map(|count| count.decodes()).collect()
}

#[test]
fn a_one_segment_day_is_built_in_one_pass_and_equals_two_passes() {
    let days = [
        (
            "matrix/INDICES_FnO/2026-10-29.bin.zst",
            MatrixKind::IndexFno,
            named(&["NIFTY", "BANKNIFTY"]),
        ),
        (
            "matrix/STOCKS/2026-10-29.bin.zst",
            MatrixKind::Stocks,
            named(&["M&M", "ABB", "RELIANCE"]),
        ),
    ];
    for (file, kind, symbols) in days {
        for columns in [&SOME[..], &WIRE_ORDER[..]] {
            let archive = archive_copy(&[file]);
            let root = archive.path();
            take(root);
            let read =
                open_matrix_day(files_in(root, kind), &symbols, columns, DAY_BUDGET_BYTES).unwrap();
            assert!(matches!(read, ReadMatrix::Built { .. }), "{file}");
            assert_eq!(decodes(root), [1], "{file}");
            let (planned, built) = two_pass(files_in(root, kind), &symbols, columns);
            assert_eq!(read.heap_bytes(), planned, "{file}");
            let day = read.build().unwrap();
            assert_eq!(day.heap_bytes(), built.heap_bytes(), "{file}");
            assert_eq!(day, built, "{file}");
        }
    }
}

#[test]
fn a_day_with_two_segments_is_planned() {
    let root = fixtures().join("matrix");
    let symbols = named(&["M&M"]);
    let read = open_matrix_day(
        files_in(&root, MatrixKind::Stocks),
        &symbols,
        &SOME,
        DAY_BUDGET_BYTES,
    )
    .unwrap();
    assert!(matches!(read, ReadMatrix::Planned(_)));
    let (planned, built) = two_pass(files_in(&root, MatrixKind::Stocks), &symbols, &SOME);
    assert_eq!(read.heap_bytes(), planned);
    assert_eq!(read.build().unwrap(), built);
}

fn records(raw: &[u8]) -> Vec<Vec<u8>> {
    let mut framer = Framer::new(raw);
    let mut found = Vec::new();
    let mut from = 0;
    while let Ok(Step::Record(_)) = framer.next_step() {
        let to = framer.consumed() as usize;
        found.push(raw[from..to].to_vec());
        from = to;
    }
    found
}

#[test]
fn a_repeated_second_falls_back_to_the_plan() {
    let source = fixtures().join("matrix/INDICES_FnO/2026-10-29.bin.zst");
    let framed = records(&decompressed(&source));
    assert_eq!(framed.len(), 4);
    let repeated: Vec<u8> = [&framed[0], &framed[1], &framed[2], &framed[2], &framed[3]]
        .into_iter()
        .flatten()
        .copied()
        .collect();
    let archive = tempfile::tempdir().unwrap();
    let folder = archive.path().join("INDICES_FnO");
    std::fs::create_dir_all(&folder).unwrap();
    let encoded = zstd::encode_all(repeated.as_slice(), 3).unwrap();
    std::fs::write(folder.join("2026-10-29.bin.zst"), encoded).unwrap();
    let files = files_in(archive.path(), MatrixKind::IndexFno);
    let symbols = named(&["NIFTY"]);
    let read = open_matrix_day(files.clone(), &symbols, &SOME, DAY_BUDGET_BYTES).unwrap();
    assert!(matches!(read, ReadMatrix::Planned(_)));
    let (_, built) = two_pass(files, &symbols, &SOME);
    assert_eq!(built.duplicates(), 1);
    assert_eq!(read.build().unwrap(), built);
}

#[test]
fn a_day_past_its_room_is_planned_and_holds_no_cells() {
    let root = fixtures().join("matrix");
    let symbols = named(&["NIFTY"]);
    let files = files_in(&root, MatrixKind::IndexFno);
    let (planned, built) = two_pass(files.clone(), &symbols, &SOME);
    let read = open_matrix_day(files, &symbols, &SOME, planned - 1).unwrap();
    let ReadMatrix::Planned(plan) = read else {
        panic!("a day past its room is built");
    };
    assert_eq!(plan.heap_bytes(), planned);
    assert_eq!(plan.build().unwrap(), built);
}
