use super::*;
use crate::archive::chain::columns::WIRE_ORDER;
use crate::archive::layout::parse_date;
use crate::archive::matrix::assembly::{MatrixAssembly, MatrixIdentity};
use crate::archive::matrix::support::{LEG_NAMES, Written, matrix_day, matrix_file, written};
use crate::archive::support::fixtures;
use serde_json::Value;
use time::macros::date;

const DATE: Date = date!(2026 - 10 - 29);
const STOCKS: [&str; 5] = ["ABB", "M&M", "RELIANCE", "ZYDUSLIFE", "NOSUCH"];
const INDICES: [&str; 4] = ["NIFTY", "BANKNIFTY", "SENSEX", "FINNIFTY"];

fn names(symbols: &[&str]) -> Vec<String> {
    symbols.iter().map(|symbol| symbol.to_string()).collect()
}

fn opened(root: &str, kind: MatrixKind, symbols: &[&str], columns: &[Column]) -> MatrixDay {
    MatrixDay::open(&fixtures().join(root), kind, DATE, &names(symbols), columns).unwrap()
}

fn kept_frames(root: &str, kind: MatrixKind) -> Vec<(&'static Value, &'static Value)> {
    let day = matrix_day(root, kind.folder());
    day["kept"]
        .as_array()
        .unwrap()
        .iter()
        .map(|kept| {
            let file = matrix_file(&format!("{root}/{}", kept["file"].as_str().unwrap()));
            let frame = file["frames"]
                .as_array()
                .unwrap()
                .iter()
                .find(|f| f["timestamp_ms"] == kept["timestamp_ms"] && f["mark"] == kept["mark"])
                .unwrap();
            (file, frame)
        })
        .collect()
}

fn position(file: &Value, symbol: &str) -> Option<usize> {
    file["header"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .position(|row| row["name"] == symbol)
}

fn wire_name(column: Column) -> (&'static str, Option<usize>) {
    match column {
        Column::Price(PriceField::Bid) => ("bid_price", Some(0)),
        Column::Price(PriceField::Ask) => ("ask_price", Some(0)),
        Column::Quantity(QuantityField::BidQty) => ("bid_qty", Some(0)),
        Column::Quantity(QuantityField::AskQty) => ("ask_qty", Some(0)),
        other => (other.name(), None),
    }
}

fn written_value(want: &Written<'_>, leg: usize, column: Column, at: usize) -> Option<u64> {
    let (name, level) = wire_name(column);
    if want.zeroed(LEG_NAMES[leg].0, name, level.map(|level| level as u64), at) {
        return None;
    }
    Some(match level {
        None => want.scalar(leg, name, at),
        Some(level) => want.depth(leg, name, level, at),
    })
}

fn check_day(root: &str, kind: MatrixKind, symbols: &[&str]) -> (usize, usize) {
    let day = opened(root, kind, symbols, &WIRE_ORDER);
    let kept = kept_frames(root, kind);
    assert_eq!(day.len(), kept.len(), "{root} {kind:?}");
    let (mut values, mut held_legs) = (0, 0);
    for (frame, (file, written_frame)) in kept.iter().enumerate() {
        assert_eq!(
            Some(day.timestamp_ms(frame)),
            written_frame["timestamp_ms"].as_u64()
        );
        let want = written(written_frame);
        for (row, symbol) in symbols.iter().enumerate() {
            assert_eq!(day.row_of(symbol), Some(row));
            let at = position(file, symbol);
            let futures = at.map_or(0, |at| {
                file["header"]["rows"][at]["futures"].as_u64().unwrap() as usize
            });
            for (leg, (_, kind_of_leg)) in LEG_NAMES.iter().enumerate() {
                let held = at.is_some() && leg <= futures;
                let place = format!("{symbol} frame {frame} leg {leg}");
                assert_eq!(day.has_leg(frame, row, *kind_of_leg), held, "{place}");
                held_legs += usize::from(held);
                let expiry = at.filter(|_| held && leg > 0).map(|at| {
                    let refs = &file["tickvault_reader"]["refs"][at]["futures"][leg - 1];
                    parse_date(refs["expiry"].as_str().unwrap()).unwrap()
                });
                assert_eq!(day.expiry(frame, row, *kind_of_leg), expiry, "{place}");
                for column in WIRE_ORDER {
                    let value = at
                        .filter(|_| held)
                        .map(|at| written_value(&want, leg, column, at));
                    match column {
                        Column::Price(field) => assert_eq!(
                            day.price(frame, row, *kind_of_leg, field),
                            value.flatten().map(|v| i64::try_from(v).unwrap()),
                            "{place} {}",
                            column.name()
                        ),
                        Column::Quantity(field) => assert_eq!(
                            day.quantity(frame, row, *kind_of_leg, field),
                            value.map(|v| v.unwrap_or(0)),
                            "{place} {}",
                            column.name()
                        ),
                    }
                    values += 1;
                }
            }
        }
    }
    (values, held_legs)
}

#[test]
fn every_kept_frame_holds_every_value_its_rows_were_written_with() {
    assert_eq!(
        check_day("matrix", MatrixKind::Stocks, &STOCKS),
        (7 * 5 * 4 * 15, 4 * 11 + 3 * 13)
    );
    assert_eq!(
        check_day("matrix", MatrixKind::IndexFno, &INDICES),
        (3 * 4 * 4 * 15, 3 * 11)
    );
}

#[test]
fn a_row_is_read_by_its_symbol_in_each_frame_s_own_segment() {
    let day = opened("matrix", MatrixKind::Stocks, &STOCKS, &WIRE_ORDER);
    let (abb, mm, nosuch) = (0, 1, 4);
    let frames: Vec<bool> = (0..day.len())
        .map(|frame| day.has_leg(frame, abb, Leg::Spot))
        .collect();
    assert_eq!(frames, [false, false, true, true, true, false, false]);
    assert!(day.listed(abb) && day.listed(mm) && !day.listed(nosuch));
    assert!((0..day.len()).all(|frame| day.has_leg(frame, mm, Leg::FutFar)));
    assert_eq!(day.row_of("TCS"), None);
    assert_eq!(day.symbols(), names(&STOCKS));
    assert_eq!((day.kind(), day.date()), (MatrixKind::Stocks, DATE));
    assert_eq!((day.duplicates(), day.refused_frames()), (1, 0));
}

#[test]
fn an_unused_future_slot_and_an_unlisted_row_are_unknown() {
    let day = opened("matrix", MatrixKind::Stocks, &STOCKS, &WIRE_ORDER);
    let (zydus, nosuch) = (3, 4);
    for frame in 0..day.len() {
        assert!(day.has_leg(frame, zydus, Leg::FutMid));
        assert!(!day.has_leg(frame, zydus, Leg::FutFar));
        assert_eq!(day.price(frame, zydus, Leg::FutFar, PriceField::Ltp), None);
        assert_eq!(
            day.quantity(frame, zydus, Leg::FutFar, QuantityField::Oi),
            None
        );
        assert_eq!(day.expiry(frame, zydus, Leg::FutFar), None);
        assert_eq!(day.expiry(frame, zydus, Leg::Spot), None);
        for leg in Leg::ALL {
            assert_eq!(day.price(frame, nosuch, leg, PriceField::Ask), None);
            assert_eq!(
                day.quantity(frame, nosuch, leg, QuantityField::Volume),
                None
            );
        }
    }
    assert_eq!(
        day.expiry(0, 1, Leg::FutCurrent),
        Some(date!(2026 - 11 - 24))
    );
}

#[test]
fn a_day_s_frames_are_found_by_their_second() {
    let day = opened("matrix", MatrixKind::IndexFno, &INDICES, &WIRE_ORDER);
    let first = 1_793_245_500;
    assert_eq!(
        (0..day.len()).map(|f| day.second(f)).collect::<Vec<_>>(),
        [first, first + 1, first + 2]
    );
    assert_eq!(day.at_second(first + 1), Some(1));
    assert_eq!(day.at_second(first + 3), None);
    assert_eq!(day.at_or_before(first - 1), None);
    assert_eq!(day.at_or_before(first + 9), Some(2));
    assert_eq!(
        (day.first_from(first + 1), day.first_from(first + 3)),
        (1, 3)
    );
    assert!(!day.is_empty());
}

#[test]
fn a_refused_frame_is_not_in_the_day_and_a_refused_file_refuses_it() {
    let broken = fixtures().join("matrix_broken/short_payload");
    let day = MatrixDay::open(
        &broken,
        MatrixKind::Stocks,
        DATE,
        &names(&["M&M"]),
        &WIRE_ORDER,
    );
    let day = day.unwrap();
    assert_eq!((day.len(), day.refused_frames()), (5, 1));
    let refused = fixtures().join("matrix_broken/unknown_schema");
    let error = MatrixDay::open(&refused, MatrixKind::Stocks, DATE, &[], &WIRE_ORDER);
    assert_eq!(
        error.map(|day| day.len()).map_err(|e| e.kind()),
        Err("file_refused")
    );
    let missing = MatrixDay::open(
        &fixtures().join("archive"),
        MatrixKind::Stocks,
        DATE,
        &[],
        &WIRE_ORDER,
    );
    assert_eq!(
        missing.map(|day| day.len()),
        Err(DayError::Missing {
            underlying: "STOCKS".to_string(),
            date: DATE
        })
    );
    let later = MatrixDay::open(
        &fixtures().join("matrix"),
        MatrixKind::IndexFno,
        date!(2026 - 10 - 30),
        &[],
        &WIRE_ORDER,
    );
    assert_eq!(
        later.map(|day| day.len()).map_err(|e| e.to_string()),
        Err("no INDICES_FnO file for 2026-10-30".to_string())
    );
}

#[test]
fn only_the_columns_asked_for_are_held() {
    let columns = [
        Column::Price(PriceField::Ltp),
        Column::Price(PriceField::Ltp),
    ];
    let day = opened("matrix", MatrixKind::IndexFno, &INDICES, &columns);
    assert!(day.holds(Column::Price(PriceField::Ltp)));
    assert!(!day.holds(Column::Price(PriceField::Bid)));
    assert!(!day.holds(Column::Quantity(QuantityField::Volume)));
}

#[test]
#[should_panic(expected = "the day holds the quantity column it is asked for")]
fn a_column_the_day_does_not_hold_is_never_read_as_unknown() {
    let day = opened(
        "matrix",
        MatrixKind::IndexFno,
        &INDICES,
        &[Column::Price(PriceField::Ltp)],
    );
    day.quantity(0, 0, Leg::Spot, QuantityField::Volume);
}

fn header_lot(file: &Value, at: usize, leg: usize) -> Option<u32> {
    let reference = &file["tickvault_reader"]["refs"][at];
    let lot = match leg {
        0 => &reference["lot_size"],
        future => &reference["futures"][future - 1]["lot_size"],
    };
    lot.as_u64().map(|lot| u32::try_from(lot).unwrap())
}

fn lots_of(root: &str, kind: MatrixKind, symbols: &[&str]) -> usize {
    let day = opened(root, kind, symbols, &WIRE_ORDER);
    let mut known = 0;
    for (frame, (file, _)) in kept_frames(root, kind).iter().enumerate() {
        for (row, symbol) in symbols.iter().enumerate() {
            let at = position(file, symbol);
            for (leg, (_, of_leg)) in LEG_NAMES.iter().enumerate() {
                let want = at
                    .filter(|_| day.has_leg(frame, row, *of_leg))
                    .and_then(|at| header_lot(file, at, leg));
                let place = format!("{symbol} frame {frame} leg {leg}");
                assert_eq!(day.lot_size(frame, row, *of_leg), want, "{place}");
                known += usize::from(want.is_some());
            }
        }
    }
    known
}

#[test]
fn a_matrix_day_gives_each_legs_lot_from_its_frames_own_header() {
    assert_eq!(
        lots_of("matrix", MatrixKind::Stocks, &STOCKS),
        4 * 11 + 3 * 13
    );
    assert_eq!(lots_of("matrix", MatrixKind::IndexFno, &INDICES), 3 * 8);
    let stocks = opened("matrix", MatrixKind::Stocks, &STOCKS, &WIRE_ORDER);
    let (abb, mm) = (0, 1);
    let last = (0..stocks.len())
        .rfind(|frame| stocks.has_leg(*frame, abb, Leg::Spot))
        .unwrap();
    assert_eq!(stocks.lot_size(last, mm, Leg::Spot), Some(1));
    assert_eq!(stocks.lot_size(last, mm, Leg::FutMid), Some(200));
    assert_eq!(stocks.lot_size(last, abb, Leg::FutCurrent), Some(125));
    assert_eq!(stocks.lot_size(last, abb, Leg::FutMid), None);
    let abb_lots: Vec<Option<u32>> = (0..stocks.len())
        .map(|frame| stocks.lot_size(frame, abb, Leg::FutCurrent))
        .collect();
    assert!(abb_lots.contains(&None) && abb_lots.contains(&Some(125)));
    let indices = opened("matrix", MatrixKind::IndexFno, &INDICES, &WIRE_ORDER);
    assert_eq!(indices.lot_size(0, 0, Leg::Spot), None);
    assert_eq!(indices.lot_size(0, 0, Leg::FutCurrent), Some(65));
    assert_eq!(indices.lot_size(0, 2, Leg::FutMid), Some(20));
    assert_eq!(indices.lot_size(0, 2, Leg::FutFar), None);
}

#[test]
fn an_assembled_matrix_day_has_no_header_lot() {
    let identity = MatrixIdentity {
        kind: MatrixKind::Stocks,
        date: DATE,
        duplicates: 0,
        refused_frames: 0,
    };
    let expiries = [Some(date!(2026 - 11 - 24)), None, None];
    let mut assembly = MatrixAssembly::new(
        identity,
        &names(&["M&M"]),
        &WIRE_ORDER,
        [(1_793_245_500_000, 0)].into_iter(),
        &[Some(expiries)],
    );
    assembly.allocate();
    let day = assembly.finish();
    assert!(day.has_leg(0, 0, Leg::Spot) && day.has_leg(0, 0, Leg::FutCurrent));
    assert_eq!(day.lot_size(0, 0, Leg::Spot), None);
    assert_eq!(day.lot_size(0, 0, Leg::FutCurrent), None);
}
