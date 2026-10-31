use super::*;
use crate::archive::matrix::header::parse_header;
use crate::archive::matrix::support::{
    DEPTH_NAMES, LEG_NAMES, PRICE_NAMES, QUANTITY_NAMES, Written, kind_of, matrix, matrix_file,
    matrix_files, records, written,
};
use serde_json::Value;

const GOOD: [&str; 3] = [
    "matrix/STOCKS/2026-10-29.bin.zst",
    "matrix/STOCKS/2026-10-29.p2.bin.zst",
    "matrix/INDICES_FnO/2026-10-29.bin.zst",
];

fn opened(path: &str) -> (MatrixHeader, Vec<Vec<u8>>, &'static Value) {
    let file = matrix_file(path);
    let mut found = records(file);
    let header = parse_header(kind_of(file), &found.remove(0)).unwrap();
    (header, found, file)
}

fn expected_price(
    want: &Written<'_>,
    leg: usize,
    column: &str,
    level: Option<usize>,
    row: usize,
) -> Option<i64> {
    let leg_name = LEG_NAMES[leg].0;
    if want.zeroed(leg_name, column, level.map(|v| v as u64), row) {
        return None;
    }
    let value = match level {
        None => want.scalar(leg, column, row),
        Some(level) => want.depth(leg, column, level, row),
    };
    Some(i64::try_from(value).unwrap())
}

fn expected_count(
    want: &Written<'_>,
    leg: usize,
    column: &str,
    level: Option<usize>,
    row: usize,
) -> u64 {
    let leg_name = LEG_NAMES[leg].0;
    if want.zeroed(leg_name, column, level.map(|v| v as u64), row) {
        return 0;
    }
    match level {
        None => want.scalar(leg, column, row),
        Some(level) => want.depth(leg, column, level, row),
    }
}

fn check_frame(frame: &MatrixFrame<'_>, want: &Written<'_>) -> u64 {
    let mut values = 0;
    for (leg, (_, leg_kind)) in LEG_NAMES.iter().enumerate() {
        for row in 0..frame.rows() {
            let held = frame.holds(*leg_kind, row);
            for (name, field) in PRICE_NAMES {
                let expect = expected_price(want, leg, name, None, row).filter(|_| held);
                assert_eq!(
                    frame.price(*leg_kind, field, row),
                    expect,
                    "{name} {leg} {row}"
                );
                values += 1;
            }
            for (name, field) in QUANTITY_NAMES {
                let expect = held.then_some(expected_count(want, leg, name, None, row));
                assert_eq!(
                    frame.quantity(*leg_kind, field, row),
                    expect,
                    "{name} {leg} {row}"
                );
                values += 1;
            }
            for level in 0..DEPTH_LEVELS {
                for (name, side, field) in DEPTH_NAMES {
                    let place = format!("{name} {leg} {level} {row}");
                    match field {
                        DepthField::Price => assert_eq!(
                            frame.depth_price(*leg_kind, side, level, row),
                            expected_price(want, leg, name, Some(level), row).filter(|_| held),
                            "{place}"
                        ),
                        DepthField::Quantity => assert_eq!(
                            frame.depth_quantity(*leg_kind, side, level, row),
                            held.then_some(expected_count(want, leg, name, Some(level), row)),
                            "{place}"
                        ),
                        DepthField::Orders => assert_eq!(
                            frame.depth_orders(*leg_kind, side, level, row),
                            held.then(|| u32::try_from(expected_count(
                                want,
                                leg,
                                name,
                                Some(level),
                                row
                            ))
                            .unwrap()),
                            "{place}"
                        ),
                    }
                    values += 1;
                }
            }
        }
    }
    values
}

#[test]
fn every_kept_frame_holds_every_value_it_was_written_with() {
    let (mut frames, mut values) = (0, 0);
    for path in GOOD {
        let (header, payloads, file) = opened(path);
        let listed = file["frames"].as_array().unwrap();
        assert_eq!(payloads.len(), listed.len(), "{path}");
        for (payload, entry) in payloads.iter().zip(listed) {
            let frame = MatrixFrame::parse(payload, &header).unwrap();
            assert_eq!(Some(frame.timestamp_ms()), entry["timestamp_ms"].as_u64());
            assert_eq!(frame.second(), frame.timestamp_ms() / 1000);
            assert_eq!(frame.rows(), header.rows.len());
            values += check_frame(&frame, &written(entry));
            frames += 1;
        }
    }
    assert_eq!(frames, 11);
    assert_eq!(values, 41 * 4 * (5 * 3 + 3 * 4 + 3 * 3));
}

#[test]
fn an_unused_future_slot_is_unknown_whatever_it_holds() {
    let (header, payloads, file) = opened(GOOD[0]);
    let zydus = 2;
    assert_eq!(header.rows.len(), 3);
    assert_eq!(header.rows[zydus].futures.len(), 2);
    let frame = MatrixFrame::parse(&payloads[0], &header).unwrap();
    let want = written(&file["frames"][0]);
    assert!(frame.holds(Leg::FutMid, zydus));
    assert!(!frame.holds(Leg::FutFar, zydus));
    assert!(frame.holds(Leg::Spot, zydus));
    assert_ne!(want.scalar(3, "ltp", zydus), 0);
    assert_eq!(frame.price(Leg::FutFar, MatrixPrice::Ltp, zydus), None);
    assert_eq!(
        frame.quantity(Leg::FutFar, MatrixQuantity::Volume, zydus),
        None
    );
    assert_eq!(
        frame.depth_price(Leg::FutFar, BookSide::Bid, 0, zydus),
        None
    );
    assert_eq!(
        frame.depth_quantity(Leg::FutFar, BookSide::Ask, 4, zydus),
        None
    );
    assert_eq!(
        frame.depth_orders(Leg::FutFar, BookSide::Bid, 2, zydus),
        None
    );
    assert_eq!(
        frame.price(Leg::FutMid, MatrixPrice::Ltp, zydus),
        Some(i64::try_from(want.scalar(2, "ltp", zydus)).unwrap())
    );
    let (header, payloads, _) = opened(GOOD[1]);
    let frame = MatrixFrame::parse(&payloads[0], &header).unwrap();
    let abb = 0;
    assert_eq!(header.rows[abb].futures.len(), 1);
    assert!(frame.holds(Leg::FutCurrent, abb));
    assert!(!frame.holds(Leg::FutMid, abb));
    assert_eq!(frame.price(Leg::FutMid, MatrixPrice::OhlcClose, abb), None);
}

#[test]
fn a_price_of_zero_is_unknown_and_a_quantity_of_zero_is_zero() {
    let (header, payloads, _) = opened(GOOD[0]);
    let second = MatrixFrame::parse(&payloads[1], &header).unwrap();
    assert_eq!(second.price(Leg::Spot, MatrixPrice::Ltp, 1), None);
    assert_eq!(
        second.quantity(Leg::FutCurrent, MatrixQuantity::Volume, 0),
        Some(0)
    );
    assert_eq!(second.depth_price(Leg::FutMid, BookSide::Ask, 4, 2), None);
    let (header, payloads, _) = opened(GOOD[1]);
    let fifth = MatrixFrame::parse(&payloads[1], &header).unwrap();
    assert_eq!(fifth.quantity(Leg::Spot, MatrixQuantity::Oi, 0), Some(0));
    assert_eq!(
        fifth.depth_orders(Leg::FutCurrent, BookSide::Bid, 0, 3),
        Some(0)
    );
    assert_eq!(
        fifth.price(Leg::FutCurrent, MatrixPrice::OhlcClose, 0),
        None
    );
    let (header, payloads, _) = opened(GOOD[2]);
    let third = MatrixFrame::parse(&payloads[2], &header).unwrap();
    assert_eq!(third.price(Leg::Spot, MatrixPrice::OhlcOpen, 2), None);
    assert!(third.price(Leg::Spot, MatrixPrice::OhlcOpen, 1).is_some());
}

#[test]
fn a_quantity_above_u32_max_reads_back_exactly() {
    let (header, payloads, file) = opened(GOOD[0]);
    let frame = MatrixFrame::parse(&payloads[0], &header).unwrap();
    let want = written(&file["frames"][0]).depth(3, "ask_qty", 4, 1);
    assert!(want > u64::from(u32::MAX));
    assert_eq!(
        frame.depth_quantity(Leg::FutFar, BookSide::Ask, 4, 1),
        Some(want)
    );
}

#[test]
fn each_broken_case_refuses_exactly_its_listed_record() {
    let mut refused = 0;
    for case in matrix()["broken"].as_array().unwrap() {
        let root = case["root"].as_str().unwrap();
        let Some(file) = matrix_files().iter().find(|f| f["root"] == root) else {
            panic!("{root} has no file");
        };
        if !file["file_error"].is_null() {
            continue;
        }
        let path = file["path"].as_str().unwrap();
        let (header, payloads, _) = opened(path);
        for (payload, entry) in payloads.iter().zip(file["frames"].as_array().unwrap()) {
            let verdict = validate_record(0, payload, &header).map_err(FrameRefusal::name);
            let expect = entry["expect"].as_str().unwrap();
            match expect {
                "kept" | "duplicate" => assert!(verdict.is_ok(), "{path} {entry} {verdict:?}"),
                refusal => {
                    assert_eq!(verdict, Err(refusal), "{path} {entry}");
                    refused += 1;
                }
            }
        }
    }
    assert_eq!(refused, 8);
}

#[test]
fn the_checks_run_in_their_order_and_name_the_first_fault() {
    let (header, payloads, _) = opened("matrix_broken/header_axis/STOCKS/2026-10-29.bin.zst");
    let wider = &payloads[3];
    assert_eq!(
        validate_record(0, wider, &header),
        Err(FrameRefusal::HeaderAxisMismatch)
    );
    let mut wider_and_long = wider.clone();
    wider_and_long.extend([0u8; 8]);
    assert_eq!(
        validate_record(0, &wider_and_long, &header),
        Err(FrameRefusal::TrailingBytes)
    );
    let mut wider_off_date = wider.clone();
    wider_off_date[4..12].copy_from_slice(&0u64.to_le_bytes());
    assert_eq!(
        validate_record(0, &wider_off_date, &header),
        Err(FrameRefusal::HeaderAxisMismatch)
    );
    let (header, payloads, _) = opened("matrix_broken/vector_length/STOCKS/2026-10-29.bin.zst");
    let mut short_and_long = payloads[3].clone();
    short_and_long.extend([0u8; 4]);
    assert_eq!(
        validate_record(0, &short_and_long, &header),
        Err(FrameRefusal::VectorLengthMismatch)
    );
    let (header, payloads, _) = opened("matrix_broken/depth_levels/STOCKS/2026-10-29.bin.zst");
    let mut fewer_levels_cut = payloads[3].clone();
    fewer_levels_cut.truncate(fewer_levels_cut.len() - 100);
    assert_eq!(
        validate_record(0, &fewer_levels_cut, &header),
        Err(FrameRefusal::DepthLevels)
    );
    let valid = &payloads[0];
    let mut off_date = valid.clone();
    off_date[4..12].copy_from_slice(&0u64.to_le_bytes());
    assert_eq!(
        validate_record(0, &off_date, &header),
        Err(FrameRefusal::OffDate)
    );
    assert_eq!(
        validate_record(0, &valid[..3], &header),
        Err(FrameRefusal::ShortPayload)
    );
    assert_eq!(
        validate_record(0, &[], &header),
        Err(FrameRefusal::ShortPayload)
    );
    assert_eq!(
        validate_record(0, &valid[..19], &header),
        Err(FrameRefusal::ShortPayload)
    );
}

#[test]
fn a_vector_count_beyond_the_bytes_left_is_short_before_anything_is_read() {
    let (header, payloads, _) = opened(GOOD[0]);
    let mut huge = payloads[0].clone();
    huge[20..28].copy_from_slice(&u64::MAX.to_le_bytes());
    assert_eq!(
        validate_record(0, &huge, &header),
        Err(FrameRefusal::ShortPayload)
    );
    let mut overflowing = payloads[0].clone();
    overflowing[20..28].copy_from_slice(&(u64::MAX / 4).to_le_bytes());
    assert_eq!(
        validate_record(0, &overflowing, &header),
        Err(FrameRefusal::ShortPayload)
    );
}

#[test]
fn a_frame_entry_names_its_place_width_and_sequence() {
    let (header, payloads, file) = opened(GOOD[0]);
    let entry = validate_record(77, &payloads[3], &header).unwrap();
    assert_eq!(entry.offset, 77);
    assert_eq!(entry.length, payloads[3].len());
    assert_eq!(entry.width, 3);
    assert_eq!(Some(entry.sequence), file["frames"][3]["sequence"].as_u64());
    assert_eq!(
        Some(entry.timestamp_ms),
        file["frames"][3]["timestamp_ms"].as_u64()
    );
    assert_eq!(payloads[3].len(), 20 + 4 * (336 + 288 * 3));
}

#[test]
fn a_row_outside_the_matrix_is_never_read() {
    let (header, payloads, _) = opened(GOOD[2]);
    let frame = MatrixFrame::parse(&payloads[0], &header).unwrap();
    let outside = std::panic::catch_unwind(|| frame.price(Leg::Spot, MatrixPrice::Ltp, 3));
    assert!(outside.is_err());
    let deeper = std::panic::catch_unwind(|| frame.depth_price(Leg::Spot, BookSide::Bid, 5, 0));
    assert!(deeper.is_err());
}
