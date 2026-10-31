use super::*;
use crate::archive::framing::TornTail;
use crate::archive::layout::{list_matrix_days, parse_date};
use crate::archive::matrix::columns::{Leg, MatrixPrice};
use crate::archive::matrix::frame::MatrixFrame;
use crate::archive::matrix::support::{
    kind_of, matrix_day, matrix_days, matrix_file, matrix_files, path_of, written,
};
use crate::archive::support::{Fails, decompressed, fixtures, named_counts, refusal_counts};
use serde_json::Value;
use std::io::Read;

fn segment_file(file: &Value) -> SegmentFile {
    let name = file["file"].as_str().unwrap();
    SegmentFile {
        path: path_of(file),
        relative: name.to_string(),
        segment: if name.contains(".p2.") { 2 } else { 1 },
    }
}

fn date_of(file: &Value) -> Date {
    let name = file["file"].as_str().unwrap();
    parse_date(&name.split('/').nth(1).unwrap()[..10]).unwrap()
}

fn scanned(file: &Value) -> MatrixSegmentScan {
    scan_matrix_segment(&segment_file(file), kind_of(file), date_of(file))
}

fn day_files(day: &Value) -> MatrixDayFiles {
    let kind = if day["kind"] == "STOCKS" {
        MatrixKind::Stocks
    } else {
        MatrixKind::IndexFno
    };
    let root = fixtures().join(day["root"].as_str().unwrap());
    let listing = list_matrix_days(&root, kind).unwrap();
    let date = parse_date(day["date"].as_str().unwrap()).unwrap();
    listing.days.into_iter().find(|d| d.date == date).unwrap()
}

#[test]
fn every_matrix_file_counts_as_tickvaults_scan_counts_it() {
    for file in matrix_files() {
        let path = file["path"].as_str().unwrap();
        let scan = scanned(file);
        assert_eq!(
            Some(scan.compressed_bytes),
            file["compressed_bytes"].as_u64(),
            "{path}"
        );
        let tickvault = &file["tickvault_scan"];
        if tickvault.is_null() {
            assert_eq!(
                scan.error.as_ref().map(FileError::kind),
                Some("read"),
                "{path}"
            );
            assert_eq!(scan.torn_tail, None, "{path}");
            continue;
        }
        assert_eq!(
            Some(scan.data_frames),
            tickvault["frames"].as_u64(),
            "{path}"
        );
        assert_eq!(
            scan.first_timestamp_ms,
            tickvault["first_timestamp_ms"].as_u64(),
            "{path}"
        );
        assert_eq!(
            scan.last_timestamp_ms,
            tickvault["last_timestamp_ms"].as_u64(),
            "{path}"
        );
        assert_eq!(
            Some(scan.torn_tail.is_some()),
            tickvault["truncated"].as_bool(),
            "{path}"
        );
        assert_eq!(Some(scan.raw_bytes), file["raw_bytes"].as_u64(), "{path}");
        assert_eq!(Some(scan.records), file["records"].as_u64(), "{path}");
    }
    assert_eq!(matrix_files().len(), 19);
}

#[test]
fn every_matrix_file_reports_the_refusals_resets_and_error_the_manifest_names() {
    for file in matrix_files() {
        let path = file["path"].as_str().unwrap();
        let scan = scanned(file);
        let frames = file["frames"].as_array().unwrap();
        assert_eq!(
            scan.error.as_ref().map(FileError::kind),
            file["file_error"].as_str(),
            "{path}"
        );
        if scan.error.is_some() {
            assert!(scan.entries.is_empty(), "{path}");
            continue;
        }
        let refusals: BTreeMap<String, u64> = scan
            .refusals
            .iter()
            .map(|(kind, n)| (kind.name().to_string(), *n))
            .collect();
        assert_eq!(refusals, refusal_counts(frames), "{path}");
        assert_eq!(
            Some(scan.sequence_resets),
            file["sequence_resets"].as_u64(),
            "{path}"
        );
        let valid = frames
            .iter()
            .filter(|f| f["expect"] == "kept" || f["expect"] == "duplicate")
            .count();
        assert_eq!(scan.valid_frames(), valid as u64, "{path}");
        assert_eq!(scan.schema_version, Some(1), "{path}");
        let torn = &file["torn_tail"];
        assert_eq!(
            scan.torn_tail.map(|t| t.offset),
            torn["offset"].as_u64(),
            "{path}"
        );
        assert_eq!(
            scan.torn_tail.map(|t| t.available),
            torn["available"].as_u64(),
            "{path}"
        );
    }
}

#[test]
fn every_matrix_day_keeps_exactly_the_frames_the_manifest_names() {
    for day in matrix_days() {
        let root = day["root"].as_str().unwrap();
        let scan = scan_matrix_day(&day_files(day));
        let kept: Vec<(u64, &str)> = scan
            .kept
            .iter()
            .map(|frame| {
                let file = scan.segments[frame.segment].relative.as_str();
                (frame.timestamp_ms, file)
            })
            .collect();
        let want: Vec<(u64, &str)> = day["kept"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| {
                (
                    k["timestamp_ms"].as_u64().unwrap(),
                    k["file"].as_str().unwrap(),
                )
            })
            .collect();
        assert_eq!(kept, want, "{root}");
        assert_eq!(Some(scan.duplicates), day["duplicates"].as_u64(), "{root}");
        assert_eq!(
            scan.error.as_ref().map(DayError::kind),
            day["day_error"].as_str(),
            "{root}"
        );
        let refusals: BTreeMap<String, u64> = scan
            .refusals()
            .iter()
            .map(|(kind, n)| (kind.name().to_string(), *n))
            .collect();
        assert_eq!(refusals, named_counts(&day["refused"]), "{root}");
        assert_eq!(
            scan.refused_frames(),
            refusals.values().sum::<u64>(),
            "{root}"
        );
        if day["day_error"].is_null() {
            assert_eq!(scan.schema_versions(), [1], "{root}");
        }
    }
    assert_eq!(matrix_days().len(), 18);
}

#[test]
fn each_kept_frame_is_read_against_its_own_segment_s_header() {
    let day = matrix_day("matrix", "STOCKS");
    let scan = scan_matrix_day(&day_files(day));
    assert_eq!(scan.kind, MatrixKind::Stocks);
    assert_eq!(scan.segments.len(), 2);
    let raws: Vec<Vec<u8>> = scan
        .segments
        .iter()
        .map(|s| decompressed(&fixtures().join("matrix").join(&s.relative)))
        .collect();
    let mut seen = Vec::new();
    for kept in &scan.kept {
        let segment = &scan.segments[kept.segment];
        let entry = segment.entries[kept.entry];
        let at = entry.offset as usize + 4;
        let payload = &raws[kept.segment][at..at + entry.length];
        let header = segment.header.as_ref().unwrap();
        let frame = MatrixFrame::parse(payload, header).unwrap();
        let file = matrix_file(&format!("matrix/{}", segment.relative));
        let listed = file["frames"]
            .as_array()
            .unwrap()
            .iter()
            .find(|f| f["timestamp_ms"].as_u64() == Some(kept.timestamp_ms))
            .unwrap();
        let want = written(listed);
        assert_eq!(frame.rows(), want.numbers.len());
        assert_eq!(
            frame.price(Leg::Spot, MatrixPrice::Ltp, 0),
            Some(i64::try_from(want.scalar(0, "ltp", 0)).unwrap())
        );
        seen.push((want.mark(), want.numbers[0], frame.rows()));
    }
    assert_eq!(
        seen,
        [
            (1, 1, 3),
            (2, 1, 3),
            (4, 4, 4),
            (5, 4, 4),
            (6, 4, 4),
            (7, 1, 3),
            (8, 1, 3)
        ]
    );
    assert_eq!(
        scan.first_timestamp_ms(),
        scan.kept.first().map(|k| k.timestamp_ms)
    );
    assert_eq!(
        scan.last_timestamp_ms(),
        scan.kept.last().map(|k| k.timestamp_ms)
    );
    let raw: u64 = scan.segments.iter().map(|s| s.raw_bytes).sum();
    assert_eq!(scan.raw_bytes(), raw);
    assert!(scan.decode_time() >= scan.segments[0].decode_time);
}

#[test]
fn a_matrix_file_that_fails_part_way_keeps_none_of_its_frames() {
    let good = matrix_file("matrix/STOCKS/2026-10-29.bin.zst");
    let raw = decompressed(&path_of(good));
    let mut failing = MatrixSegmentScan::empty(&segment_file(good));
    scan_matrix_stream(
        &mut failing,
        raw.as_slice().chain(Fails),
        MatrixKind::Stocks,
        date_of(good),
        &mut |_, _, _| {},
    );
    assert_eq!(failing.error.as_ref().map(FileError::kind), Some("read"));
    assert_eq!(failing.valid_frames(), 0);
    assert_eq!(failing.sequence_resets, 0);
    assert_eq!(failing.data_frames, 5);
    let refused = matrix_file("matrix_broken/unknown_schema/STOCKS/2026-10-29.bin.zst");
    let raw = decompressed(&path_of(refused));
    let mut failing = MatrixSegmentScan::empty(&segment_file(refused));
    scan_matrix_stream(
        &mut failing,
        raw.as_slice().chain(Fails),
        MatrixKind::Stocks,
        date_of(refused),
        &mut |_, _, _| {},
    );
    assert_eq!(failing.error.as_ref().map(FileError::kind), Some("read"));
}

#[test]
fn a_refused_file_refuses_its_day_and_keeps_nothing() {
    let day = matrix_day("matrix_broken/unknown_schema", "STOCKS");
    let scan = scan_matrix_day(&day_files(day));
    assert_eq!(
        scan.error,
        Some(DayError::FileRefused {
            file: "STOCKS/2026-10-29.bin.zst".to_string(),
            error: FileError::UnknownSchema(2),
        })
    );
    assert!(scan.kept.is_empty());
    assert_eq!(scan.duplicates, 0);
    let torn = matrix_day("matrix_broken/torn_payload", "STOCKS");
    let scan = scan_matrix_day(&day_files(torn));
    assert_eq!(scan.error, None);
    assert!(matches!(
        scan.segments[0].torn_tail,
        Some(TornTail {
            declared_len: Some(_),
            ..
        })
    ));
}
