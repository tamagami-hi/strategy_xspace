use super::*;
use crate::archive::layout::parse_date;
use crate::archive::matrix::support::{kind_of, matrix_file, matrix_files, records};
use time::macros::date;

fn first_record(path: &str) -> Vec<u8> {
    records(matrix_file(path)).swap_remove(0)
}

fn stock_header() -> Vec<u8> {
    first_record("matrix/STOCKS/2026-10-29.bin.zst")
}

#[test]
fn every_matrix_header_reads_as_the_manifest_lists_it() {
    let mut read = 0;
    for file in matrix_files() {
        let error = file["file_error"].as_str();
        if file["header"].is_null()
            || matches!(error, Some("read" | "unknown_schema" | "bad_header"))
        {
            continue;
        }
        let path = file["path"].as_str().unwrap();
        let header = parse_header(kind_of(file), &records(file)[0]).unwrap();
        let listed = &file["header"];
        assert_eq!(
            header.trading_date,
            parse_date(listed["trading_date"].as_str().unwrap()).unwrap(),
            "{path}"
        );
        let futures: Vec<u64> = listed["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row["futures"].as_u64().unwrap())
            .collect();
        assert_eq!(
            header
                .rows
                .iter()
                .map(|row| row.futures.len() as u64)
                .collect::<Vec<_>>(),
            futures,
            "{path}"
        );
        assert_eq!(
            Some(header.rows.len() as u64),
            file["tickvault_header_axis"].as_u64(),
            "{path}"
        );
        read += 1;
    }
    assert_eq!(read, 13);
}

#[test]
fn every_row_names_its_instrument_and_its_futures_expiries_as_tickvault_reads_them() {
    let mut rows = 0;
    for file in matrix_files() {
        let Some(refs) = file["tickvault_reader"]["refs"].as_array() else {
            continue;
        };
        let path = file["path"].as_str().unwrap();
        let header = parse_header(kind_of(file), &records(file)[0]).unwrap();
        assert_eq!(header.rows.len(), refs.len(), "{path}");
        for (row, listed) in header.rows.iter().zip(refs) {
            assert_eq!(row.symbol, listed["symbol"].as_str().unwrap(), "{path}");
            let expiries: Vec<Date> = listed["futures"]
                .as_array()
                .unwrap()
                .iter()
                .map(|future| parse_date(future["expiry"].as_str().unwrap()).unwrap())
                .collect();
            let read: Vec<Date> = row.futures.iter().map(|future| future.expiry).collect();
            assert_eq!(read, expiries, "{path} {}", row.symbol);
            rows += 1;
        }
    }
    assert_eq!(rows, 10);
}

#[test]
fn every_row_reads_its_kite_tokens_and_lot_sizes_as_tickvault_reads_them() {
    let mut futures = 0;
    for file in matrix_files() {
        let Some(refs) = file["tickvault_reader"]["refs"].as_array() else {
            continue;
        };
        let path = file["path"].as_str().unwrap();
        let header = parse_header(kind_of(file), &records(file)[0]).unwrap();
        for (row, listed) in header.rows.iter().zip(refs) {
            assert_eq!(
                Some(row.spot_token),
                listed["spot_token"].as_u64(),
                "{path}"
            );
            let lot = listed["lot_size"].as_u64().map(|lot| lot as u32);
            assert_eq!(row.lot_size, lot, "{path} {}", row.symbol);
            let written: Vec<(u64, u32)> = listed["futures"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| {
                    (
                        f["token"].as_u64().unwrap(),
                        f["lot_size"].as_u64().unwrap() as u32,
                    )
                })
                .collect();
            let read: Vec<(u64, u32)> = row.futures.iter().map(|f| (f.token, f.lot_size)).collect();
            assert_eq!(read, written, "{path} {}", row.symbol);
            futures += read.len();
        }
    }
    assert_eq!(futures, 25);
}

#[test]
fn a_row_with_fewer_than_three_futures_says_how_many_it_has() {
    let header = parse_header(MatrixKind::Stocks, &stock_header()).unwrap();
    let futures: Vec<usize> = header.rows.iter().map(|row| row.futures.len()).collect();
    assert_eq!(futures, [3, 3, 2]);
    let p2 = first_record("matrix/STOCKS/2026-10-29.p2.bin.zst");
    let header = parse_header(MatrixKind::Stocks, &p2).unwrap();
    let futures: Vec<usize> = header.rows.iter().map(|row| row.futures.len()).collect();
    assert_eq!(futures, [1, 3, 3, 2]);
    let index = first_record("matrix/INDICES_FnO/2026-10-29.bin.zst");
    let header = parse_header(MatrixKind::IndexFno, &index).unwrap();
    let futures: Vec<usize> = header.rows.iter().map(|row| row.futures.len()).collect();
    assert_eq!(futures, [3, 3, 2]);
}

#[test]
fn the_refused_headers_are_refused_at_file_level() {
    let refused = |case: &str, kind: &str| {
        let payload = first_record(&format!("matrix_broken/{case}/{kind}/2026-10-29.bin.zst"));
        let kind = if kind == "STOCKS" {
            MatrixKind::Stocks
        } else {
            MatrixKind::IndexFno
        };
        parse_header(kind, &payload)
    };
    assert_eq!(
        refused("unknown_schema", "STOCKS"),
        Err(FileError::UnknownSchema(2))
    );
    assert_eq!(
        refused("too_many_futures", "STOCKS"),
        Err(FileError::BadHeader("futures"))
    );
    assert_eq!(
        refused("bad_expiry", "STOCKS"),
        Err(FileError::BadHeader("expiry"))
    );
    assert_eq!(
        refused("index_fno_futures", "INDICES_FnO"),
        Err(FileError::BadHeader("futures"))
    );
    assert_eq!(refused("no_header", "STOCKS"), Err(FileError::NoHeader));
    let mismatched = refused("date_mismatch", "STOCKS").unwrap();
    assert_eq!(
        mismatched.check_path(date!(2026 - 10 - 29)),
        Err(FileError::HeaderMismatch {
            field: "trading_date",
            found: "2026-10-28".to_string(),
            expected: "2026-10-29".to_string(),
        })
    );
    let header = parse_header(MatrixKind::Stocks, &stock_header()).unwrap();
    assert_eq!(header.check_path(date!(2026 - 10 - 29)), Ok(()));
}

#[test]
fn a_stock_header_read_as_an_index_fno_one_is_refused_never_misread() {
    let refused = parse_header(MatrixKind::IndexFno, &stock_header());
    assert!(
        matches!(refused, Err(FileError::BadHeader(_))),
        "{refused:?}"
    );
}

#[test]
fn a_malformed_matrix_header_is_bad_never_guessed() {
    let whole = stock_header();
    let mut trailing = whole.clone();
    trailing.extend([0u8; 3]);
    assert_eq!(
        parse_header(MatrixKind::Stocks, &trailing),
        Err(FileError::BadHeader("trailing bytes"))
    );
    for cut in 1..whole.len() - 8 {
        let short = &whole[..whole.len() - cut];
        let parsed = parse_header(MatrixKind::Stocks, short);
        assert!(
            matches!(parsed, Err(FileError::BadHeader(_))),
            "{cut}: {parsed:?}"
        );
    }
    let mut not_a_date = whole.clone();
    let at = 4 + 4 + 8;
    not_a_date[at..at + 10].copy_from_slice(b"2026-10-32");
    assert_eq!(
        parse_header(MatrixKind::Stocks, &not_a_date),
        Err(FileError::BadHeader("trading_date"))
    );
}
