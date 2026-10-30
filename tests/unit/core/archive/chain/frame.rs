use super::*;
use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side};
use crate::archive::chain::header::{MAX_STRIKES_PER_FRAME, parse_header};
use crate::archive::support::{
    file, files, flag, price_value, quantity_value, records, spot_value, strikes_of, zero_cell,
};
use serde_json::Value;
use time::macros::date;

const SIDES: [(Side, &str, u8); 2] = [(Side::Call, "call", 0), (Side::Put, "put", 1)];
const IN_SESSION_MS: u64 = 1_788_234_300_200;

fn readable() -> impl Iterator<Item = &'static Value> {
    files().iter().filter(|f| f["file_error"].is_null())
}

fn header(schema_version: u32, header_axis: Option<Vec<i64>>) -> ChainHeader {
    ChainHeader {
        schema_version,
        trading_date: date!(2026 - 09 - 01),
        underlying: "NIFTY".to_string(),
        expiry_date: date!(2026 - 09 - 01),
        tickvault_rate: 0.052603,
        header_axis,
    }
}

fn payload(tag: u32, timestamp_ms: u64, widths: &[usize], strikes: &[i64]) -> Vec<u8> {
    let mut out = tag.to_le_bytes().to_vec();
    out.extend(timestamp_ms.to_le_bytes());
    out.extend(7u64.to_le_bytes());
    out.extend(2_456_705i64.to_le_bytes());
    out.extend(1_234i64.to_le_bytes());
    for (index, width) in widths.iter().enumerate() {
        out.extend((*width as u64).to_le_bytes());
        let axis = index == COLUMNS_PER_SIDE && widths.len() == 31;
        let values: Vec<i64> = if axis {
            strikes.to_vec()
        } else {
            vec![1; *width]
        };
        for value in values {
            out.extend(value.to_le_bytes());
        }
    }
    out
}

fn ascending(width: usize) -> Vec<i64> {
    (0..width as i64).map(|k| 2_450_000 + 5_000 * k).collect()
}

fn verdict(entry: &Value, ordinal: usize) -> (Vec<u8>, ChainHeader) {
    let found = records(entry);
    (found[ordinal].1.clone(), parse_header(&found[0].1).unwrap())
}

#[test]
fn every_record_is_valid_or_refused_with_the_kind_the_manifest_names() {
    let (mut valid, mut refused) = (0, 0);
    for entry in readable() {
        let found = records(entry);
        let header = parse_header(&found[0].1).unwrap();
        let written = entry["frames"].as_array().unwrap();
        assert_eq!(found.len() - 1, written.len(), "{}", entry["path"]);
        for ((offset, bytes), frame) in found[1..].iter().zip(written) {
            let expect = frame["expect"].as_str().unwrap();
            match validate_record(*offset, bytes, &header) {
                Ok(found) => {
                    assert!(["kept", "duplicate"].contains(&expect), "{frame}");
                    assert_eq!(found.offset, *offset);
                    assert_eq!(found.length, bytes.len());
                    assert_eq!(found.timestamp_ms, frame["timestamp_ms"].as_u64().unwrap());
                    assert_eq!(found.sequence, frame["sequence"].as_u64().unwrap());
                    assert_eq!(found.width as u64, frame["width"].as_u64().unwrap());
                    valid += 1;
                }
                Err(refusal) => {
                    assert_eq!(refusal.name(), expect, "{} {frame}", entry["path"]);
                    refused += 1;
                }
            }
        }
    }
    assert_eq!((valid, refused), (173, 17));
}

#[test]
fn each_broken_case_refuses_exactly_its_fourth_record() {
    let cases = [
        ("vector_length", "vector_length_mismatch"),
        ("axis_unsorted", "axis_not_ascending"),
        ("axis_duplicate", "axis_not_ascending"),
        ("axis_empty", "axis_empty"),
        ("axis_too_wide", "axis_too_wide"),
        ("axis_not_positive", "axis_not_positive"),
        ("short_payload", "short_payload"),
        ("trailing_bytes", "trailing_bytes"),
        ("unknown_tag", "unknown_tag"),
        ("off_date", "off_date"),
    ];
    for (case, kind) in cases {
        let entry = file(&format!("broken/{case}/INDICES/NIFTY/2026-09-02.bin.zst"));
        let found = records(entry);
        let header = parse_header(&found[0].1).unwrap();
        let verdicts: Vec<_> = found[1..]
            .iter()
            .map(|(offset, bytes)| validate_record(*offset, bytes, &header).err())
            .collect();
        let refused: Vec<_> = verdicts
            .iter()
            .enumerate()
            .filter(|(_, v)| v.is_some())
            .collect();
        assert_eq!(refused.len(), 1, "{case}");
        assert_eq!(refused[0].0, 3, "{case}");
        assert_eq!(refused[0].1.map(FrameRefusal::name), Some(kind), "{case}");
    }
    let entry = file("broken/second_header/INDICES/NIFTY/2026-09-02.bin.zst");
    let (bytes, header) = verdict(entry, 5);
    assert_eq!(
        validate_record(0, &bytes, &header),
        Err(FrameRefusal::UnexpectedHeader)
    );
}

#[test]
fn every_value_of_every_valid_frame_is_the_one_written() {
    let mut cells = 0;
    for entry in readable() {
        let found = records(entry);
        let header = parse_header(&found[0].1).unwrap();
        for ((_, bytes), frame) in found[1..].iter().zip(entry["frames"].as_array().unwrap()) {
            let Ok(view) = ChainFrame::parse(bytes, &header) else {
                continue;
            };
            let mark = frame["mark"].as_i64().unwrap();
            let strikes = strikes_of(frame);
            assert_eq!(view.timestamp_ms(), frame["timestamp_ms"].as_u64().unwrap());
            assert_eq!(view.second(), view.timestamp_ms() / 1000);
            assert_eq!(view.sequence(), frame["sequence"].as_u64().unwrap());
            assert_eq!(view.width(), strikes.len());
            assert_eq!(view.strikes().collect::<Vec<_>>(), strikes);
            let spot = (!flag(frame, "spot_zero")).then_some(spot_value(frame, mark));
            let vix = (!flag(frame, "vix_zero")).then_some(1_234 + mark);
            assert_eq!((view.spot(), view.vix()), (spot, vix));
            for (side, side_name, k) in SIDES {
                for (position, strike) in strikes.iter().enumerate() {
                    for (p, field) in PriceField::ALL.into_iter().enumerate() {
                        let name = Column::Price(field).name();
                        let written = price_value(*strike, mark, p as i64, i64::from(k));
                        let expected =
                            (!zero_cell(frame, side_name, name, position)).then_some(written);
                        assert_eq!(view.price(side, field, position), expected);
                        cells += 1;
                    }
                    for (q, field) in QuantityField::ALL.into_iter().enumerate() {
                        let name = Column::Quantity(field).name();
                        let written =
                            quantity_value(mark as u64, q as u64, position as u64, u64::from(k));
                        let expected = if zero_cell(frame, side_name, name, position) {
                            0
                        } else {
                            written
                        };
                        assert_eq!(view.quantity(side, field, position), expected);
                        cells += 1;
                    }
                }
            }
        }
    }
    assert_eq!(cells, 30 * 1_363);
}

#[test]
fn a_schema_2_frame_takes_its_own_axis_even_after_a_same_width_slide() {
    let entry = file("archive/INDICES/NIFTY/2026-09-01.bin.zst");
    let (first, header) = verdict(entry, 1);
    let (slid, _) = verdict(entry, 14);
    let first = ChainFrame::parse(&first, &header).unwrap();
    let slid = ChainFrame::parse(&slid, &header).unwrap();
    assert_eq!(first.width(), slid.width());
    assert_eq!((first.strike(0), slid.strike(0)), (2_450_000, 2_460_000));
    assert_eq!(
        slid.price(Side::Call, PriceField::Ltp, 0),
        Some(2_460_000 + 1_400)
    );
}

#[test]
fn a_schema_1_frame_takes_the_header_axis_and_one_of_another_width_is_refused() {
    let entry = file("archive/INDICES/NIFTY/2026-08-27.bin.zst");
    let found = records(entry);
    let header = parse_header(&found[0].1).unwrap();
    let axis = header.header_axis.clone().unwrap();
    let first = ChainFrame::parse(&found[1].1, &header).unwrap();
    assert_eq!(first.strikes().collect::<Vec<_>>(), axis);
    for (_, bytes) in &found[9..15] {
        assert_eq!(
            validate_record(0, bytes, &header),
            Err(FrameRefusal::HeaderAxisMismatch)
        );
    }
    assert!(ChainFrame::parse(&found[15].1, &header).is_ok());
}

#[test]
fn a_frame_of_101_strikes_is_accepted() {
    let entry = file("archive/INDICES/NIFTY/2026-10-29.bin.zst");
    let (bytes, header) = verdict(entry, 2);
    let view = ChainFrame::parse(&bytes, &header).unwrap();
    assert_eq!(view.width(), MAX_STRIKES_PER_FRAME);
    assert_eq!(view.strike(100), 2_850_000);
}

#[test]
fn a_price_of_zero_is_unknown_and_a_quantity_of_zero_is_zero() {
    let found = records(file("archive/INDICES/NIFTY/2026-09-01.bin.zst"));
    let header = parse_header(&found[0].1).unwrap();
    let view = |ordinal: usize| ChainFrame::parse(&found[ordinal].1, &header).unwrap();
    assert_eq!(view(6).spot(), None);
    assert_eq!(view(6).vix(), Some(1_240));
    assert_eq!(view(7).vix(), None);
    assert_eq!(view(8).price(Side::Put, PriceField::Bid, 4), None);
    assert_eq!(
        view(8).price(Side::Call, PriceField::Bid, 4),
        Some(2_475_000 + 800 + 10)
    );
    assert_eq!(view(9).quantity(Side::Call, QuantityField::Volume, 2), 0);
    assert_eq!(
        view(9).quantity(Side::Put, QuantityField::Volume, 2),
        2_090_021
    );
}

#[test]
fn the_checks_run_in_their_order_and_name_the_first_fault() {
    let v2 = header(2, None);
    let three = ascending(3);
    let valid = payload(1, IN_SESSION_MS, &[3; 31], &three);
    assert!(validate_record(0, &valid, &v2).is_ok());
    let cut = &valid[..valid.len() - 8];
    assert_eq!(
        validate_record(0, cut, &v2),
        Err(FrameRefusal::ShortPayload)
    );
    let mut uneven = [3; 31];
    uneven[30] = 2;
    let mut mismatched = payload(1, IN_SESSION_MS, &uneven, &three);
    mismatched.extend([0; 8]);
    assert_eq!(
        validate_record(0, &mismatched, &v2),
        Err(FrameRefusal::VectorLengthMismatch)
    );
    let mut trailing = valid.clone();
    trailing.extend([0; 8]);
    assert_eq!(
        validate_record(0, &trailing, &v2),
        Err(FrameRefusal::TrailingBytes)
    );
    let descending: Vec<i64> = three.iter().rev().copied().collect();
    let late = IN_SESSION_MS + 86_400_000;
    let unsorted_and_late = payload(1, late, &[3; 31], &descending);
    assert_eq!(
        validate_record(0, &unsorted_and_late, &v2),
        Err(FrameRefusal::AxisNotAscending)
    );
    let late_only = payload(1, late, &[3; 31], &three);
    assert_eq!(
        validate_record(0, &late_only, &v2),
        Err(FrameRefusal::OffDate)
    );
    let empty = payload(1, IN_SESSION_MS, &[0; 31], &[]);
    assert_eq!(
        validate_record(0, &empty, &v2),
        Err(FrameRefusal::AxisEmpty)
    );
    let wide = payload(1, IN_SESSION_MS, &[102; 31], &ascending(102));
    assert_eq!(
        validate_record(0, &wide, &v2),
        Err(FrameRefusal::AxisTooWide)
    );
    let negative = payload(1, IN_SESSION_MS, &[3; 31], &[-5_000, 0, 5_000]);
    assert_eq!(
        validate_record(0, &negative, &v2),
        Err(FrameRefusal::AxisNotPositive)
    );
}

#[test]
fn a_record_is_first_judged_by_its_tag() {
    let v2 = header(2, None);
    assert_eq!(
        validate_record(0, &[1, 0, 0], &v2),
        Err(FrameRefusal::ShortPayload)
    );
    assert_eq!(
        validate_record(0, &1u32.to_le_bytes(), &v2),
        Err(FrameRefusal::ShortPayload)
    );
    assert_eq!(
        validate_record(0, &0u32.to_le_bytes(), &v2),
        Err(FrameRefusal::UnexpectedHeader)
    );
    assert_eq!(
        validate_record(0, &9u32.to_le_bytes(), &v2),
        Err(FrameRefusal::UnknownTag)
    );
}

#[test]
fn a_schema_1_frame_must_match_its_header_axis_after_its_vectors_agree() {
    let v1 = header(1, Some(ascending(3)));
    assert!(validate_record(0, &payload(1, IN_SESSION_MS, &[3; 30], &[]), &v1).is_ok());
    let narrow = payload(1, IN_SESSION_MS, &[2; 30], &[]);
    assert_eq!(
        validate_record(0, &narrow, &v1),
        Err(FrameRefusal::HeaderAxisMismatch)
    );
    let mut uneven = [4; 30];
    uneven[0] = 3;
    let mixed = payload(1, IN_SESSION_MS, &uneven, &[]);
    assert_eq!(
        validate_record(0, &mixed, &v1),
        Err(FrameRefusal::VectorLengthMismatch)
    );
    let v1_bytes = payload(1, IN_SESSION_MS, &[3; 30], &[]);
    let view = ChainFrame::parse(&v1_bytes, &v1).unwrap();
    assert_eq!(view.strike(2), 2_460_000);
    assert_eq!(view.price(Side::Put, PriceField::OhlcClose, 2), Some(1));
}

#[test]
#[should_panic(expected = "position 3 is outside a frame of width 3")]
fn a_position_outside_the_frame_is_a_bug_never_a_neighbours_value() {
    let v2 = header(2, None);
    let bytes = payload(1, IN_SESSION_MS, &[3; 31], &ascending(3));
    let view = ChainFrame::parse(&bytes, &v2).unwrap();
    view.price(Side::Call, PriceField::Ltp, 3);
}
