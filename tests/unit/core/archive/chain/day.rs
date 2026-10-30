use super::*;
use crate::archive::chain::columns::{PriceField, QuantityField, Side};
use crate::archive::chain::scan::scan_day;
use crate::archive::error::FileError;
use crate::archive::support::{
    day, day_files, day_identity, days, flag, mark_of, named, named_counts, price_value,
    quantity_value, spot_value, strikes_of,
};
use serde_json::Value;
use std::collections::BTreeMap;
use time::macros::date;

const FIRST_09_01: u64 = 1_788_234_300;

fn opened(day: &Value) -> Result<ChainDay, DayError> {
    let (root, underlying, date) = day_identity(day);
    ChainDay::open(&root, underlying, date)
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
fn every_day_keeps_exactly_the_frames_the_manifest_names() {
    let (mut open, mut refused) = (0, 0);
    for day in days() {
        let label = format!("{} {}", day["root"], day["date"]);
        match opened(day) {
            Ok(chain) => {
                let kept: Vec<(u64, i64)> = chain
                    .frames()
                    .map(|f| (f.timestamp_ms(), mark_of(&f)))
                    .collect();
                let expected: Vec<(u64, i64)> = day["kept"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|k| {
                        (
                            k["timestamp_ms"].as_u64().unwrap(),
                            k["mark"].as_i64().unwrap(),
                        )
                    })
                    .collect();
                assert_eq!(kept, expected, "{label}");
                assert_eq!(chain.len(), expected.len());
                assert_eq!(chain.is_empty(), expected.is_empty());
                assert_eq!(
                    chain.duplicates(),
                    day["duplicates"].as_u64().unwrap(),
                    "{label}"
                );
                let refusals: BTreeMap<String, u64> = chain
                    .scan()
                    .refusals()
                    .iter()
                    .map(|(kind, n)| (kind.name().to_string(), *n))
                    .collect();
                assert_eq!(refusals, named_counts(&day["refused"]), "{label}");
                assert_eq!(chain.refused_frames(), refusals.values().sum::<u64>());
                assert_eq!(
                    chain.expiry_date().to_string(),
                    day["expiry_date"].as_str().unwrap()
                );
                assert_eq!(
                    chain.axis_untrusted(),
                    day["axis_untrusted"].as_bool().unwrap(),
                    "{label}"
                );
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
fn only_the_days_with_a_schema_1_segment_are_untrusted() {
    let untrusted = |date: &str| {
        opened(day("archive", "NIFTY", date))
            .unwrap()
            .axis_untrusted()
    };
    assert!(untrusted("2026-08-27"));
    assert!(untrusted("2026-08-31"));
    assert!(!untrusted("2026-09-01"));
    assert!(!untrusted("2026-10-29"));
    let banknifty = opened(day("archive", "BANKNIFTY", "2026-09-01")).unwrap();
    assert!(!banknifty.axis_untrusted());
    assert_eq!(banknifty.underlying(), named("BANKNIFTY"));
    assert_eq!(banknifty.date(), date!(2026 - 09 - 01));
    assert_eq!(banknifty.expiry_date(), date!(2026 - 09 - 29));
}

#[test]
fn every_kept_frame_holds_the_values_its_frame_was_written_with() {
    let mut checked = 0;
    for day in days().iter().filter(|d| d["day_error"].is_null()) {
        let chain = opened(day).unwrap();
        let written = written_frames(day);
        for frame in chain.frames() {
            let mark = mark_of(&frame);
            let source = written
                .iter()
                .find(|w| w["mark"] == mark && w["timestamp_ms"] == frame.timestamp_ms())
                .unwrap();
            let strikes = strikes_of(source);
            assert_eq!(frame.strikes().collect::<Vec<_>>(), strikes);
            assert_eq!(frame.sequence(), source["sequence"].as_u64().unwrap());
            let spot = (!flag(source, "spot_zero")).then_some(spot_value(source, mark));
            assert_eq!(frame.spot(), spot);
            for (position, strike) in strikes.iter().enumerate() {
                let close = price_value(*strike, mark, 6, 1);
                assert_eq!(
                    frame.price(Side::Put, PriceField::OhlcClose, position),
                    Some(close)
                );
                let low = quantity_value(mark as u64, 7, position as u64, 0);
                assert_eq!(
                    frame.quantity(Side::Call, QuantityField::OiDayLow, position),
                    low
                );
            }
            checked += 1;
        }
    }
    assert_eq!(checked, 159);
}

#[test]
fn a_second_is_found_exactly_or_at_or_before() {
    let chain = opened(day("archive", "NIFTY", "2026-09-01")).unwrap();
    let mark_at = |second| chain.at_second(second).map(|f| mark_of(&f));
    let mark_before = |second| chain.at_or_before(second).map(|f| mark_of(&f));
    assert_eq!(mark_at(FIRST_09_01 + 12), Some(13));
    assert_eq!(mark_at(FIRST_09_01 + 13), Some(12));
    assert_eq!(mark_at(FIRST_09_01 + 7), None);
    assert_eq!(mark_before(FIRST_09_01 + 7), Some(7));
    assert_eq!(mark_before(FIRST_09_01 + 4), Some(7));
    assert_eq!(mark_before(FIRST_09_01 - 1), None);
    assert_eq!(mark_at(FIRST_09_01 - 1), None);
    assert_eq!(mark_before(FIRST_09_01 + 86_400), Some(16));
    assert_eq!(chain.frame(0).second(), FIRST_09_01);
}

#[test]
fn a_refused_frame_never_displaces_a_valid_one_in_its_second() {
    let chain = opened(day("broken/axis_unsorted", "NIFTY", "2026-09-02")).unwrap();
    let marks: Vec<i64> = chain.frames().map(|f| mark_of(&f)).collect();
    assert_eq!(marks, [1, 2, 3, 5, 6, 7, 8, 9, 10]);
    assert_eq!(chain.duplicates(), 0);
    assert_eq!(chain.refused_frames(), 1);
}

#[test]
fn segments_whose_headers_disagree_refuse_the_day() {
    let error = opened(day("broken/segments_disagree", "NIFTY", "2026-09-02"))
        .err()
        .unwrap();
    assert_eq!(error.kind(), "segments_disagree");
    let text = error.to_string();
    assert!(
        text.contains("2026-09-08") && text.contains("2026-09-15"),
        "{text}"
    );
}

#[test]
fn a_day_with_a_file_that_cannot_be_read_is_refused_whole() {
    let error = opened(day("broken/zstd_truncated", "NIFTY", "2026-09-02"))
        .err()
        .unwrap();
    match error {
        DayError::FileRefused { file, error } => {
            assert_eq!(file, "INDICES/NIFTY/2026-09-02.bin.zst");
            assert!(matches!(error, FileError::Read(_)), "{error}");
        }
        other => panic!("{other}"),
    }
}

#[test]
fn a_day_with_no_file_is_an_error() {
    let root = crate::archive::support::fixtures().join("archive");
    let missing = ChainDay::open(&root, named("NIFTY"), date!(2026 - 08 - 28))
        .err()
        .unwrap();
    assert_eq!(missing.kind(), "missing");
    assert_eq!(missing.to_string(), "no NIFTY file for 2026-08-28");
    let no_folder = ChainDay::open(&root, named("SENSEX"), date!(2026 - 08 - 31))
        .err()
        .unwrap();
    assert_eq!(no_folder.kind(), "missing");
}

#[test]
fn the_streaming_scan_and_the_day_in_memory_agree_on_every_count() {
    for day in days().iter().filter(|d| d["day_error"].is_null()) {
        let streamed = scan_day(&day_files(day));
        let chain = opened(day).unwrap();
        let in_memory = chain.scan();
        assert_eq!(in_memory.kept, streamed.kept);
        assert_eq!(in_memory.duplicates, streamed.duplicates);
        for (a, b) in in_memory.segments.iter().zip(&streamed.segments) {
            assert_eq!(a.relative, b.relative);
            assert_eq!(
                (
                    a.records,
                    a.data_frames,
                    a.first_timestamp_ms,
                    a.last_timestamp_ms
                ),
                (
                    b.records,
                    b.data_frames,
                    b.first_timestamp_ms,
                    b.last_timestamp_ms
                )
            );
            assert_eq!(
                (a.raw_bytes, a.compressed_bytes),
                (b.raw_bytes, b.compressed_bytes)
            );
            assert_eq!(
                (a.torn_tail, a.sequence_resets),
                (b.torn_tail, b.sequence_resets)
            );
            assert_eq!(
                (&a.entries, &a.refusals, &a.header),
                (&b.entries, &b.refusals, &b.header)
            );
        }
    }
}
