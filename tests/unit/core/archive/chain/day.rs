use super::*;
use crate::archive::chain::columns::{Column, PriceField, QuantityField, Side, WIRE_ORDER};
use crate::archive::chain::scan::scan_day;
use crate::archive::support::{
    day, day_files, day_identity, days, fixtures, flag, named, named_counts, price_value,
    quantity_value, spot_value, strikes_of, zero_cell,
};
use serde_json::Value;
use std::sync::Arc;
use time::macros::date;

const FIRST_09_01: u64 = 1_788_234_300;
const IN_SESSION_MS: u64 = 1_788_234_300_200;
const EXAMPLE_A: [Column; 5] = [
    Column::Price(PriceField::Ltp),
    Column::Price(PriceField::Bid),
    Column::Price(PriceField::Ask),
    Column::Quantity(QuantityField::BidQty),
    Column::Quantity(QuantityField::AskQty),
];

fn opened_with(day: &Value, columns: &[Column]) -> Result<DayColumns, DayError> {
    let (root, underlying, date) = day_identity(day);
    DayColumns::open(&root, underlying, date, columns)
}

fn opened(day: &Value) -> Result<DayColumns, DayError> {
    opened_with(day, &EXAMPLE_A)
}

fn mark(columns: &DayColumns, frame: usize) -> i64 {
    let ltp = columns
        .price(frame, Side::Call, PriceField::Ltp, 0)
        .unwrap();
    (ltp - columns.strikes(frame)[0]) / 100
}

fn kept(columns: &DayColumns) -> Vec<(u64, i64)> {
    (0..columns.len())
        .map(|frame| (columns.timestamp_ms(frame), mark(columns, frame)))
        .collect()
}

fn written_frames(day: &Value) -> Vec<&'static Value> {
    let root = day["root"].as_str().unwrap();
    day["segments"]
        .as_array()
        .unwrap()
        .iter()
        .flat_map(|file| {
            let entry =
                crate::archive::support::file(&format!("{root}/{}", file.as_str().unwrap()));
            entry["frames"].as_array().unwrap().iter()
        })
        .collect()
}

#[test]
fn every_day_opens_with_the_frames_and_counts_the_manifest_names() {
    let (mut open, mut refused) = (0, 0);
    for day in days() {
        let label = format!("{} {}", day["root"], day["date"]);
        match opened(day) {
            Ok(columns) => {
                let expected: Vec<(u64, i64)> = day["kept"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|k| {
                        let ts = k["timestamp_ms"].as_u64().unwrap();
                        (ts, k["mark"].as_i64().unwrap())
                    })
                    .collect();
                assert_eq!(kept(&columns), expected, "{label}");
                assert_eq!(columns.is_empty(), expected.is_empty(), "{label}");
                let duplicates = day["duplicates"].as_u64().unwrap();
                assert_eq!(columns.duplicates(), duplicates, "{label}");
                let refusals = named_counts(&day["refused"]).values().sum::<u64>();
                assert_eq!(columns.refused_frames(), refusals, "{label}");
                let expiry = columns.expiry_date().to_string();
                assert_eq!(expiry, day["expiry_date"].as_str().unwrap(), "{label}");
                let untrusted = day["axis_untrusted"].as_bool().unwrap();
                assert_eq!(columns.axis_untrusted(), untrusted, "{label}");
                assert_eq!(columns.underlying().name(), day["underlying"], "{label}");
                assert_eq!(columns.date().to_string(), day["date"], "{label}");
                open += 1;
            }
            Err(error) => {
                assert_eq!(Some(error.kind()), day["day_error"].as_str(), "{label}");
                refused += 1;
            }
        }
    }
    assert_eq!((open, refused), (19, 7));
}

#[test]
fn every_kept_frame_holds_every_value_it_was_written_with() {
    let mut checked = 0;
    for day in days().iter().filter(|d| d["day_error"].is_null()) {
        let columns = opened_with(day, &WIRE_ORDER).unwrap();
        let written = written_frames(day);
        for frame in 0..columns.len() {
            let mark = mark(&columns, frame);
            let source = written
                .iter()
                .find(|w| w["mark"] == mark && w["timestamp_ms"] == columns.timestamp_ms(frame))
                .unwrap();
            let strikes = strikes_of(source);
            assert_eq!(columns.strikes(frame), strikes);
            assert_eq!(columns.width(frame), strikes.len());
            let spot = (!flag(source, "spot_zero")).then_some(spot_value(source, mark));
            let vix = (!flag(source, "vix_zero")).then_some(1_234 + mark);
            assert_eq!((columns.spot(frame), columns.vix(frame)), (spot, vix));
            for (side, name, k) in [(Side::Call, "call", 0), (Side::Put, "put", 1)] {
                for (position, strike) in strikes.iter().enumerate() {
                    for (p, field) in PriceField::ALL.into_iter().enumerate() {
                        let zero = zero_cell(source, name, Column::Price(field).name(), position);
                        let want = (!zero).then(|| price_value(*strike, mark, p as i64, k));
                        assert_eq!(columns.price(frame, side, field, position), want);
                    }
                    for (q, field) in QuantityField::ALL.into_iter().enumerate() {
                        let zero =
                            zero_cell(source, name, Column::Quantity(field).name(), position);
                        let value =
                            quantity_value(mark as u64, q as u64, position as u64, k as u64);
                        let want = if zero { 0 } else { value };
                        assert_eq!(columns.quantity(frame, side, field, position), want);
                    }
                }
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 159);
}

#[test]
fn only_the_columns_asked_for_are_held_on_both_sides() {
    let columns = opened(day("archive", "NIFTY", "2026-09-01")).unwrap();
    for column in EXAMPLE_A {
        assert!(columns.holds(column), "{}", column.name());
    }
    for column in [
        Column::Quantity(QuantityField::Oi),
        Column::Quantity(QuantityField::Volume),
        Column::Price(PriceField::OhlcClose),
    ] {
        assert!(!columns.holds(column), "{}", column.name());
    }
    let repeated = [
        Column::Price(PriceField::Ltp),
        Column::Price(PriceField::Ltp),
    ];
    let once = opened_with(day("archive", "NIFTY", "2026-10-29"), &repeated).unwrap();
    assert_eq!(once.heap_bytes(), 3 * (32 + 101 * 2 * 4) + 8 + 8 * 101);
}

#[test]
#[should_panic(expected = "the day holds the quantity column it is asked for")]
fn a_column_the_day_does_not_hold_is_never_read_as_unknown() {
    let columns = opened(day("archive", "NIFTY", "2026-09-01")).unwrap();
    columns.quantity(0, Side::Call, QuantityField::Oi, 0);
}

fn string(out: &mut Vec<u8>, text: &str) {
    out.extend((text.len() as u64).to_le_bytes());
    out.extend(text.as_bytes());
}

fn wide_frame(calls: &[(usize, [i64; 2])]) -> Vec<u8> {
    let mut out = 1u32.to_le_bytes().to_vec();
    out.extend(IN_SESSION_MS.to_le_bytes());
    out.extend(0u64.to_le_bytes());
    out.extend(2_456_705i64.to_le_bytes());
    out.extend(1_234i64.to_le_bytes());
    for vector in 0..31 {
        let values = match vector {
            15 => [2_450_000, 2_455_000],
            _ => calls
                .iter()
                .find(|(at, _)| *at == vector)
                .map_or([1, 1], |(_, values)| *values),
        };
        out.extend(2u64.to_le_bytes());
        for value in values {
            out.extend(value.to_le_bytes());
        }
    }
    out
}

fn archive_with_one_frame(frame: &[u8]) -> tempfile::TempDir {
    let mut header = 0u32.to_le_bytes().to_vec();
    header.extend(2u32.to_le_bytes());
    for text in ["2026-09-01", "NIFTY", "2026-09-01"] {
        string(&mut header, text);
    }
    header.extend(0.052603f64.to_le_bytes());
    let mut raw = Vec::new();
    for record in [&header[..], frame] {
        raw.extend((record.len() as u32).to_le_bytes());
        raw.extend(record);
    }
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("INDICES/NIFTY");
    std::fs::create_dir_all(&folder).unwrap();
    let compressed = zstd::encode_all(&raw[..], 3).unwrap();
    std::fs::write(folder.join("2026-09-01.bin.zst"), compressed).unwrap();
    root
}

#[test]
fn a_quantity_above_u32_max_and_a_price_outside_i32_read_back_exactly() {
    let above = 5_000_000_000_i64;
    let frame = wide_frame(&[
        (0, [3_000_000_000, -3_000_000_000]),
        (5, [i64::from(i32::MIN), i64::from(i32::MAX)]),
        (1, [above, i64::from(u32::MAX)]),
        (2, [i64::from(u32::MAX) - 1, 7]),
    ]);
    let root = archive_with_one_frame(&frame);
    let columns = [
        Column::Price(PriceField::Ltp),
        Column::Price(PriceField::Bid),
        Column::Quantity(QuantityField::Oi),
        Column::Quantity(QuantityField::Volume),
    ];
    let day = DayColumns::open(root.path(), named("NIFTY"), date!(2026 - 09 - 01), &columns);
    let day = day.unwrap();
    let price = |field, position| day.price(0, Side::Call, field, position);
    let quantity = |field, position| day.quantity(0, Side::Call, field, position);
    assert_eq!(price(PriceField::Ltp, 0), Some(3_000_000_000));
    assert_eq!(price(PriceField::Ltp, 1), Some(-3_000_000_000));
    assert_eq!(price(PriceField::Bid, 0), Some(i64::from(i32::MIN)));
    assert_eq!(price(PriceField::Bid, 1), Some(i64::from(i32::MAX)));
    assert_eq!(quantity(QuantityField::Oi, 0), 5_000_000_000);
    assert_eq!(quantity(QuantityField::Oi, 1), u64::from(u32::MAX));
    assert_eq!(quantity(QuantityField::Volume, 0), u64::from(u32::MAX) - 1);
    assert_eq!(quantity(QuantityField::Volume, 1), 7);
    assert_eq!(day.price(0, Side::Put, PriceField::Ltp, 0), Some(1));
    let narrow = 32 + 2 * 8 * 4 + 8 + 2 * 8;
    assert_eq!(day.heap_bytes(), narrow + 5 * 16);
}

#[test]
fn two_threads_read_one_shared_day() {
    let shared = Arc::new(opened_with(day("archive", "NIFTY", "2026-10-29"), &WIRE_ORDER).unwrap());
    let total = |day: &DayColumns| -> i64 {
        (0..day.len())
            .flat_map(|frame| (0..day.width(frame)).map(move |position| (frame, position)))
            .filter_map(|(frame, position)| day.price(frame, Side::Put, PriceField::Ask, position))
            .sum()
    };
    let alone = total(&shared);
    let readers: Vec<_> = (0..2)
        .map(|_| {
            let day = Arc::clone(&shared);
            std::thread::spawn(move || total(&day))
        })
        .collect();
    let sums: Vec<i64> = readers.into_iter().map(|t| t.join().unwrap()).collect();
    assert_eq!(sums, [alone, alone]);
    assert_eq!(Arc::strong_count(&shared), 1);
}

#[test]
fn a_second_is_found_exactly_or_at_or_before() {
    let columns = opened(day("archive", "NIFTY", "2026-09-01")).unwrap();
    let mark_at = |second| columns.at_second(second).map(|f| mark(&columns, f));
    let mark_before = |second| columns.at_or_before(second).map(|f| mark(&columns, f));
    assert_eq!(mark_at(FIRST_09_01 + 12), Some(13));
    assert_eq!(mark_at(FIRST_09_01 + 13), Some(12));
    assert_eq!(mark_at(FIRST_09_01 + 7), None);
    assert_eq!(mark_before(FIRST_09_01 + 7), Some(7));
    assert_eq!(mark_before(FIRST_09_01 + 4), Some(7));
    assert_eq!(mark_before(FIRST_09_01 - 1), None);
    assert_eq!(mark_at(FIRST_09_01 - 1), None);
    assert_eq!(mark_before(FIRST_09_01 + 86_400), Some(16));
    assert_eq!(columns.second(0), FIRST_09_01);
}

#[test]
fn a_refused_frame_never_displaces_a_valid_one_and_bad_days_are_refused() {
    let columns = opened(day("broken/axis_unsorted", "NIFTY", "2026-09-02")).unwrap();
    let marks: Vec<i64> = (0..columns.len()).map(|f| mark(&columns, f)).collect();
    assert_eq!(marks, [1, 2, 3, 5, 6, 7, 8, 9, 10]);
    assert_eq!((columns.duplicates(), columns.refused_frames()), (0, 1));
    let disagree = opened(day("broken/segments_disagree", "NIFTY", "2026-09-02")).unwrap_err();
    assert_eq!(disagree.kind(), "segments_disagree");
    let text = disagree.to_string();
    assert!(
        text.contains("2026-09-08") && text.contains("2026-09-15"),
        "{text}"
    );
    let unreadable = opened(day("broken/zstd_truncated", "NIFTY", "2026-09-02")).unwrap_err();
    let refused = match unreadable {
        DayError::FileRefused { file, error } => Some((file, error.kind())),
        _ => None,
    };
    assert_eq!(
        refused,
        Some(("INDICES/NIFTY/2026-09-02.bin.zst".to_string(), "read"))
    );
    let root = fixtures().join("archive");
    let missing = DayColumns::open(&root, named("NIFTY"), date!(2026 - 08 - 28), &EXAMPLE_A);
    let missing = missing.unwrap_err();
    assert_eq!(missing.to_string(), "no NIFTY file for 2026-08-28");
    let no_folder = DayColumns::open(&root, named("SENSEX"), date!(2026 - 08 - 31), &EXAMPLE_A);
    assert_eq!(no_folder.unwrap_err().kind(), "missing");
}

#[test]
fn the_columns_hold_the_frames_the_streaming_scan_keeps() {
    for day in days().iter().filter(|d| d["day_error"].is_null()) {
        let streamed = scan_day(&day_files(day));
        let columns = opened(day).unwrap();
        let times: Vec<u64> = streamed.kept.iter().map(|f| f.timestamp_ms).collect();
        let held: Vec<u64> = (0..columns.len())
            .map(|f| columns.timestamp_ms(f))
            .collect();
        assert_eq!(held, times);
        assert_eq!(columns.duplicates(), streamed.duplicates);
        assert_eq!(columns.refused_frames(), streamed.refused_frames());
    }
}
