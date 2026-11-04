use super::*;
use crate::archive::layout::SegmentFile;
use crate::archive::support::{
    Fails, day, day_file, day_files, days, decompressed, files, named, named_counts,
    refusal_counts, strikes_of,
};
use serde_json::Value;
use time::macros::date;

fn each_segment(mut check: impl FnMut(&Value, &SegmentScan)) -> usize {
    let mut seen = 0;
    for day in days() {
        for segment in &scan_day(&day_files(day)).segments {
            check(day_file(day, &segment.relative), segment);
            seen += 1;
        }
    }
    seen
}

fn names(refusals: &BTreeMap<FrameRefusal, u64>) -> BTreeMap<String, u64> {
    refusals
        .iter()
        .map(|(kind, n)| (kind.name().to_string(), *n))
        .collect()
}

fn whole_then_failing(day: &Value) -> (SegmentScan, SegmentScan) {
    let files = day_files(day);
    let file = &files.segments[0];
    let whole = scan_segment(file, files.underlying, files.date);
    let raw = decompressed(&file.path);
    let mut failing = SegmentScan::empty(file);
    let reader = raw.as_slice().chain(Fails);
    scan_stream(&mut failing, reader, files.underlying, files.date);
    (whole, failing)
}

#[test]
fn every_file_counts_as_tickvaults_scan_counts_it() {
    let seen = each_segment(|entry, segment| {
        let path = entry["path"].as_str().unwrap();
        assert_eq!(
            segment.compressed_bytes,
            entry["compressed_bytes"].as_u64().unwrap()
        );
        let tickvault = &entry["tickvault_scan"];
        if tickvault.is_null() {
            assert_eq!(
                segment.error.as_ref().map(FileError::kind),
                Some("read"),
                "{path}"
            );
            assert_eq!(segment.torn_tail, None, "{path}");
            return;
        }
        assert_eq!(
            segment.data_frames,
            tickvault["frames"].as_u64().unwrap(),
            "{path}"
        );
        assert_eq!(
            segment.first_timestamp_ms,
            tickvault["first_timestamp_ms"].as_u64()
        );
        assert_eq!(
            segment.last_timestamp_ms,
            tickvault["last_timestamp_ms"].as_u64()
        );
        assert_eq!(
            segment.torn_tail.is_some(),
            tickvault["truncated"].as_bool().unwrap()
        );
        assert_eq!(
            segment.raw_bytes,
            entry["raw_bytes"].as_u64().unwrap(),
            "{path}"
        );
        assert_eq!(
            segment.records,
            entry["records"].as_u64().unwrap(),
            "{path}"
        );
    });
    assert_eq!(seen, 28);
}

#[test]
fn every_file_reports_the_refusals_resets_and_error_the_manifest_names() {
    each_segment(|entry, segment| {
        let path = entry["path"].as_str().unwrap();
        let frames = entry["frames"].as_array().unwrap();
        assert_eq!(
            segment.error.as_ref().map(FileError::kind),
            entry["file_error"].as_str(),
            "{path}"
        );
        if segment.error.is_some() {
            assert!(segment.entries.is_empty(), "{path}");
            return;
        }
        assert_eq!(names(&segment.refusals), refusal_counts(frames), "{path}");
        assert_eq!(
            segment.refused_frames(),
            refusal_counts(frames).values().sum::<u64>()
        );
        assert_eq!(
            segment.sequence_resets,
            entry["sequence_resets"].as_u64().unwrap(),
            "{path}"
        );
        let valid = frames
            .iter()
            .filter(|f| f["expect"] == "kept" || f["expect"] == "duplicate")
            .count();
        assert_eq!(segment.valid_frames(), valid as u64, "{path}");
        let header = segment.header.as_ref().unwrap();
        assert_eq!(Some(header.schema_version), segment.schema_version);
        assert_eq!(
            header.schema_version as u64,
            entry["header"]["schema_version"].as_u64().unwrap()
        );
        let torn = &entry["torn_tail"];
        assert_eq!(segment.torn_tail.map(|t| t.offset), torn["offset"].as_u64());
        assert_eq!(
            segment.torn_tail.map(|t| t.available),
            torn["available"].as_u64()
        );
    });
}

#[test]
fn a_scan_fingerprints_every_decompressed_byte_with_crc32c() {
    for day in days() {
        let files = day_files(day);
        for (file, segment) in files.segments.iter().zip(&scan_day(&files).segments) {
            if segment.error.is_none() {
                let raw = decompressed(&file.path);
                assert_eq!(
                    segment.fingerprint,
                    crc32c::crc32c(&raw),
                    "{}",
                    file.relative
                );
            }
        }
    }
}

#[test]
fn sequence_resets_show_where_tickvault_restarted() {
    let resets = |date: &str| {
        let files = day_files(day("archive", "NIFTY", date));
        scan_day(&files).segments[0].sequence_resets
    };
    assert_eq!(resets("2026-09-01"), 2);
    assert_eq!(resets("2026-08-27"), 1);
    assert_eq!(resets("2026-10-29"), 0);
}

#[test]
fn a_file_refused_at_its_header_is_still_walked_to_its_end() {
    let files = day_files(day("broken/unknown_schema", "NIFTY", "2026-09-02"));
    let segment = &scan_day(&files).segments[0];
    assert_eq!(segment.error, Some(FileError::UnknownSchema(3)));
    assert_eq!(segment.schema_version, Some(3));
    assert_eq!((segment.records, segment.data_frames), (11, 10));
    assert_eq!(segment.valid_frames(), 0);
}

#[test]
fn a_file_that_fails_part_way_keeps_none_of_its_frames() {
    let (whole, failing) = whole_then_failing(day("archive", "NIFTY", "2026-09-01"));
    assert_eq!(whole.error, None);
    assert!(whole.valid_frames() > 0 && whole.sequence_resets > 0);
    assert_eq!(failing.error.as_ref().map(FileError::kind), Some("read"));
    assert_eq!(
        (failing.records, failing.data_frames, failing.raw_bytes),
        (whole.records, whole.data_frames, whole.raw_bytes)
    );
    assert_eq!((failing.valid_frames(), failing.sequence_resets), (0, 0));
}

#[test]
fn a_read_failure_replaces_an_earlier_refusal() {
    let (whole, failing) = whole_then_failing(day("broken/unknown_schema", "NIFTY", "2026-09-02"));
    assert_eq!(whole.error, Some(FileError::UnknownSchema(3)));
    assert_eq!(failing.error.as_ref().map(FileError::kind), Some("read"));
    assert_eq!(failing.records, whole.records);
}

#[test]
fn a_file_that_cannot_be_opened_is_a_read_error() {
    let missing = SegmentFile {
        path: "/nonexistent/INDICES/NIFTY/2026-09-01.bin.zst".into(),
        relative: "INDICES/NIFTY/2026-09-01.bin.zst".to_string(),
        segment: 1,
    };
    let scan = scan_segment(&missing, named("NIFTY"), date!(2026 - 09 - 01));
    assert_eq!(scan.error.as_ref().map(FileError::kind), Some("read"));
    assert_eq!(
        (scan.compressed_bytes, scan.raw_bytes, scan.records),
        (0, 0, 0)
    );
}

#[test]
fn a_stream_with_no_complete_record_has_no_header() {
    for bytes in [&[][..], &[5, 0, 0, 0, 1][..]] {
        let file = SegmentFile {
            path: "INDICES/NIFTY/2026-09-01.bin.zst".into(),
            relative: "INDICES/NIFTY/2026-09-01.bin.zst".to_string(),
            segment: 1,
        };
        let mut scan = SegmentScan::empty(&file);
        scan_stream(&mut scan, bytes, named("NIFTY"), date!(2026 - 09 - 01));
        assert_eq!(scan.error, Some(FileError::NoHeader));
        assert_eq!(scan.records, 0);
    }
}

#[test]
fn a_day_is_untrusted_whole_when_any_segment_is_schema_1() {
    let mixed = scan_day(&day_files(day("archive", "NIFTY", "2026-08-31")));
    assert!(mixed.axis_untrusted());
    assert_eq!(mixed.schema_versions(), [1, 2]);
    assert_eq!(mixed.expiry_date(), Some(date!(2026 - 09 - 01)));
    assert_eq!((mixed.kept.len(), mixed.duplicates), (7, 1));
    let current = scan_day(&day_files(day("archive", "NIFTY", "2026-09-01")));
    assert!(!current.axis_untrusted());
    assert_eq!(current.schema_versions(), [2]);
}

#[test]
fn every_day_scan_matches_the_manifest_day() {
    for day in days() {
        let scanned = scan_day(&day_files(day));
        let path = format!("{} {}", day["root"], day["date"]);
        assert_eq!(
            scanned.error.as_ref().map(DayError::kind),
            day["day_error"].as_str(),
            "{path}"
        );
        assert_eq!(
            scanned.duplicates,
            day["duplicates"].as_u64().unwrap(),
            "{path}"
        );
        assert_eq!(
            scanned.kept.len(),
            day["kept"].as_array().unwrap().len(),
            "{path}"
        );
        assert_eq!(
            names(&scanned.refusals()),
            named_counts(&day["refused"]),
            "{path}"
        );
        assert_eq!(
            scanned.axis_untrusted(),
            day["axis_untrusted"].as_bool().unwrap(),
            "{path}"
        );
        let expiry = scanned.expiry_date().map(|d| d.to_string());
        assert_eq!(expiry.as_deref(), day["expiry_date"].as_str(), "{path}");
        let kept: Vec<u64> = day["kept"]
            .as_array()
            .unwrap()
            .iter()
            .map(|k| k["timestamp_ms"].as_u64().unwrap())
            .collect();
        let found: Vec<u64> = scanned.kept.iter().map(|k| k.timestamp_ms).collect();
        assert_eq!(found, kept, "{path}");
        assert_eq!(scanned.first_timestamp_ms(), kept.first().copied());
        assert_eq!(scanned.last_timestamp_ms(), kept.last().copied());
        if scanned.error.is_none() {
            assert_eq!(scanned.schema_versions(), day_versions(day), "{path}");
        }
    }
}

fn header_of(entry: &Value) -> Result<ChainHeader, FileError> {
    let path = entry["path"].as_str().unwrap();
    days()
        .iter()
        .find_map(|day| {
            let root = day["root"].as_str().unwrap();
            let files = day_files(day);
            let file = files
                .segments
                .iter()
                .find(|s| format!("{root}/{}", s.relative) == path)?;
            Some(scan_header(file, files.underlying, files.date))
        })
        .unwrap_or_else(|| panic!("{path} is in no manifest day"))
}

#[test]
fn scan_header_reads_every_file_s_header_as_the_manifest_has_it() {
    let mut read = 0;
    for entry in files() {
        let path = entry["path"].as_str().unwrap();
        let found = header_of(entry);
        if let Some(kind) = entry["file_error"].as_str() {
            assert_eq!(
                found.err().as_ref().map(FileError::kind),
                Some(kind),
                "{path}"
            );
            continue;
        }
        let header = found.unwrap();
        let manifest = &entry["header"];
        assert_eq!(
            u64::from(header.schema_version),
            manifest["schema_version"].as_u64().unwrap(),
            "{path}"
        );
        assert_eq!(
            header.trading_date.to_string(),
            manifest["trading_date"],
            "{path}"
        );
        assert_eq!(header.underlying, manifest["underlying"].as_str().unwrap());
        assert_eq!(
            header.expiry_date.to_string(),
            manifest["expiry_date"],
            "{path}"
        );
        assert_eq!(
            format!("{:016x}", header.tickvault_rate.to_bits().swap_bytes()),
            manifest["risk_free_rate_bits"].as_str().unwrap(),
            "{path}"
        );
        match header.schema_version {
            SCHEMA_HEADER_AXIS => assert_eq!(header.header_axis, Some(strikes_of(manifest))),
            _ => assert_eq!(header.header_axis, None),
        }
        read += 1;
    }
    assert_eq!(read, 22);
}

#[test]
fn scan_header_refuses_a_missing_header_a_wrong_date_and_a_cut_stream() {
    let first = |root: &str| {
        let files = day_files(day(root, "NIFTY", "2026-09-02"));
        scan_header(&files.segments[0], files.underlying, files.date)
    };
    assert_eq!(first("broken/no_header"), Err(FileError::NoHeader));
    assert_eq!(
        first("broken/date_mismatch"),
        Err(FileError::HeaderMismatch {
            field: "trading_date",
            found: "2026-09-01".to_string(),
            expected: "2026-09-02".to_string(),
        })
    );
    assert_eq!(
        first("broken/zstd_truncated")
            .err()
            .as_ref()
            .map(FileError::kind),
        Some("read")
    );
    let header = first("broken/torn_payload").unwrap();
    assert_eq!(header.expiry_date, date!(2026 - 09 - 08));
}

#[test]
fn scan_header_of_a_file_that_cannot_be_opened_is_a_read_error() {
    let file = SegmentFile {
        path: "/nonexistent/INDICES/NIFTY/2026-09-01.bin.zst".into(),
        relative: "INDICES/NIFTY/2026-09-01.bin.zst".to_string(),
        segment: 1,
    };
    let missing = scan_header(&file, named("NIFTY"), date!(2026 - 09 - 01));
    assert_eq!(missing.err().as_ref().map(FileError::kind), Some("read"));
}

fn day_versions(day: &Value) -> Vec<u32> {
    day["schema_versions"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap() as u32)
        .collect()
}
