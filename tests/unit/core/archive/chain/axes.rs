use super::*;
use crate::archive::chain::day::ChainDay;
use crate::archive::chain::scan::{DayScan, scan_day};
use crate::archive::error::{DayError, FileError};
use crate::archive::source;
use crate::archive::support::{Fails, day, day_file, day_files, day_identity, days, strikes_of};
use serde_json::Value;
use std::io::Read;

fn kept_axes(day: &Value) -> Vec<Vec<i64>> {
    scan_day_axes(&day_files(day))
        .kept_axes()
        .map(<[i64]>::to_vec)
        .collect()
}

fn manifest_kept_axes(day: &Value) -> Vec<Vec<i64>> {
    day["kept"]
        .as_array()
        .unwrap()
        .iter()
        .map(|kept| {
            day["segments"]
                .as_array()
                .unwrap()
                .iter()
                .find_map(|relative| {
                    let file = day_file(day, relative.as_str().unwrap());
                    let frame = file["frames"].as_array().unwrap().iter().find(|frame| {
                        frame["mark"] == kept["mark"]
                            && frame["timestamp_ms"] == kept["timestamp_ms"]
                    })?;
                    Some(match file["header"]["schema_version"].as_u64() {
                        Some(1) => strikes_of(&file["header"]),
                        _ => strikes_of(frame),
                    })
                })
                .unwrap_or_else(|| panic!("{kept} is in none of the day's files"))
        })
        .collect()
}

fn valid_axes_in_file_order(day: &Value) -> Vec<Vec<i64>> {
    let file = day_file(day, day["segments"][0].as_str().unwrap());
    file["frames"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|frame| frame["expect"] == "kept" || frame["expect"] == "duplicate")
        .map(strikes_of)
        .collect()
}

fn counts(scan: &DayScan) -> impl PartialEq + std::fmt::Debug {
    (
        scan.kept.clone(),
        scan.duplicates,
        scan.refusals(),
        scan.refused_frames(),
        scan.axis_untrusted(),
        scan.expiry_date(),
        scan.error.as_ref().map(DayError::kind),
        scan.segments
            .iter()
            .map(|s| (s.entries.clone(), s.records, s.raw_bytes, s.torn_tail))
            .collect::<Vec<_>>(),
    )
}

#[test]
fn every_kept_frames_axis_is_the_one_chain_day_and_the_manifest_give() {
    let mut frames = 0;
    for day in days().iter().filter(|d| d["day_error"].is_null()) {
        let label = format!("{} {}", day["root"], day["date"]);
        let (root, underlying, date) = day_identity(day);
        let chain = ChainDay::open(&root, underlying, date).unwrap();
        let in_memory: Vec<Vec<i64>> = chain.frames().map(|f| f.strikes().collect()).collect();
        let streamed = kept_axes(day);
        assert_eq!(streamed, in_memory, "{label}");
        assert_eq!(streamed, manifest_kept_axes(day), "{label}");
        frames += streamed.len();
    }
    assert_eq!(frames, 156);
}

#[test]
fn the_axis_scan_counts_every_day_as_the_plain_scan_does() {
    for day in days() {
        let label = format!("{} {}", day["root"], day["date"]);
        let files = day_files(day);
        let (with_axes, plain) = (scan_day_axes(&files), scan_day(&files));
        assert_eq!(counts(with_axes.scan()), counts(&plain), "{label}");
    }
}

#[test]
fn only_an_axis_that_differs_from_the_last_is_stored() {
    let distinct =
        |date: &str| scan_day_axes(&day_files(day("archive", "NIFTY", date))).distinct_axes();
    assert_eq!(distinct("2026-10-29"), 1);
    assert_eq!(distinct("2026-08-27"), 1);
    let written = valid_axes_in_file_order(day("archive", "NIFTY", "2026-09-01"));
    let changes = (0..written.len())
        .filter(|&i| i == 0 || written[i] != written[i - 1])
        .count();
    assert_eq!((written.len(), changes), (16, 3));
    assert_eq!(distinct("2026-09-01"), changes);
}

#[test]
fn a_file_that_fails_part_way_keeps_no_axes() {
    let files = day_files(day("archive", "NIFTY", "2026-09-01"));
    let file = &files.segments[0];
    let (whole, whole_axes) = scan_segment_axes(file, files.underlying, files.date);
    assert_eq!(whole.error, None);
    assert_eq!(whole_axes.distinct(), 3);
    let raw = source::open(&file.path).unwrap().read_all().unwrap();
    let mut failing = SegmentScan::empty(file);
    let axes = scan_stream_axes(
        &mut failing,
        raw.as_slice().chain(Fails),
        files.underlying,
        files.date,
    );
    assert_eq!(failing.error.as_ref().map(FileError::kind), Some("read"));
    assert!(failing.entries.is_empty());
    assert_eq!(axes, SegmentAxes::default());
}

#[test]
fn a_day_refused_whole_has_no_kept_axes() {
    for root in ["broken/segments_disagree", "broken/zstd_truncated"] {
        let refused = day(root, "NIFTY", "2026-09-02");
        let axes = scan_day_axes(&day_files(refused));
        assert!(axes.scan().error.is_some(), "{root}");
        assert_eq!(axes.kept_axes().count(), 0, "{root}");
    }
}
