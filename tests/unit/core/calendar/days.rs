use super::*;
use crate::archive::error::{DayError, FileError};
use crate::archive::source::opens::{Count, take};
use crate::archive::support::{ARCHIVE_FILES, archive_copy, days, fixtures};
use serde_json::Value;
use std::path::PathBuf;
use time::Weekday;
use time::macros::date;

fn fixture_days() -> Vec<IndexDay> {
    index_days(&fixtures().join("archive")).unwrap()
}

fn broken(case: &str) -> IndexDay {
    let mut found = index_days(&fixtures().join("broken").join(case)).unwrap();
    assert_eq!(found.len(), 1, "{case}");
    found.remove(0)
}

fn identity(day: &IndexDay) -> (&str, Date) {
    (day.files.underlying.name(), day.files.date)
}

fn manifest_day(written: &Value) -> IndexDay {
    let root = fixtures().join(written["root"].as_str().unwrap());
    index_days(&root)
        .unwrap()
        .into_iter()
        .find(|d| {
            d.files.underlying.name() == written["underlying"]
                && d.files.date.to_string() == written["date"]
        })
        .unwrap()
}

#[test]
fn the_fixture_archive_has_the_days_its_files_name() {
    let days = fixture_days();
    let found: Vec<_> = days.iter().map(identity).collect();
    assert_eq!(
        found,
        [
            ("BANKNIFTY", date!(2026 - 09 - 01)),
            ("NIFTY", date!(2026 - 08 - 27)),
            ("NIFTY", date!(2026 - 08 - 31)),
            ("NIFTY", date!(2026 - 09 - 01)),
            ("NIFTY", date!(2026 - 10 - 29)),
        ]
    );
    let segments: Vec<usize> = fixture_days()
        .iter()
        .map(|d| d.files.segments.len())
        .collect();
    assert_eq!(segments, [1, 1, 2, 1, 1]);
}

#[test]
fn the_dotfile_is_not_a_day() {
    let names: Vec<String> = fixture_days()
        .iter()
        .flat_map(|d| d.files.segments.iter().map(|s| s.relative.clone()))
        .collect();
    assert_eq!(names.len(), 6);
    assert!(names.iter().all(|name| !name.contains("/.")), "{names:?}");
}

#[test]
fn every_day_s_expiry_is_its_headers_as_the_manifest_has_it() {
    for written in days() {
        let day = manifest_day(written);
        let expiry = day.expiry_date().map(|d| d.to_string());
        assert_eq!(
            expiry.as_deref(),
            written["expiry_date"].as_str(),
            "{} {}",
            written["root"],
            written["date"]
        );
    }
}

#[test]
fn dte_counts_calendar_days_to_the_expiry() {
    let days = fixture_days();
    let found: Vec<_> = days
        .iter()
        .map(|d| (identity(d), d.expiry_date(), d.dte()))
        .collect();
    assert_eq!(
        found,
        [
            (
                ("BANKNIFTY", date!(2026 - 09 - 01)),
                Some(date!(2026 - 09 - 29)),
                Some(28)
            ),
            (
                ("NIFTY", date!(2026 - 08 - 27)),
                Some(date!(2026 - 09 - 01)),
                Some(5)
            ),
            (
                ("NIFTY", date!(2026 - 08 - 31)),
                Some(date!(2026 - 09 - 01)),
                Some(1)
            ),
            (
                ("NIFTY", date!(2026 - 09 - 01)),
                Some(date!(2026 - 09 - 01)),
                Some(0)
            ),
            (
                ("NIFTY", date!(2026 - 10 - 29)),
                Some(date!(2026 - 11 - 03)),
                Some(5)
            ),
        ]
    );
}

#[test]
fn dte_runs_across_a_weekend_and_a_month_end() {
    assert_eq!(date!(2026 - 08 - 28).weekday(), Weekday::Friday);
    assert_eq!(dte(date!(2026 - 09 - 01), date!(2026 - 08 - 28)), 4);
    assert_eq!(date!(2026 - 10 - 30).weekday(), Weekday::Friday);
    assert_eq!(dte(date!(2026 - 11 - 03), date!(2026 - 10 - 30)), 4);
    assert_eq!(dte(date!(2026 - 11 - 03), date!(2026 - 10 - 27)), 7);
    assert_eq!(dte(date!(2026 - 11 - 03), date!(2026 - 11 - 03)), 0);
}

#[test]
fn only_schema_1_days_are_axis_untrusted() {
    let days = fixture_days();
    let untrusted: Vec<_> = days
        .iter()
        .filter(|d| d.axis_untrusted())
        .map(identity)
        .collect();
    assert_eq!(
        untrusted,
        [
            ("NIFTY", date!(2026 - 08 - 27)),
            ("NIFTY", date!(2026 - 08 - 31)),
        ]
    );
}

#[test]
fn every_readable_day_s_axis_trust_is_the_manifest_s() {
    for written in days().iter().filter(|d| d["day_error"].is_null()) {
        let day = manifest_day(written);
        assert_eq!(day.error(), None);
        assert_eq!(
            day.axis_untrusted(),
            written["axis_untrusted"].as_bool().unwrap(),
            "{} {}",
            written["root"],
            written["date"]
        );
    }
}

#[test]
fn the_trading_dates_are_the_dates_any_source_has() {
    assert_eq!(
        trading_dates(&fixture_days()),
        [
            date!(2026 - 08 - 27),
            date!(2026 - 08 - 31),
            date!(2026 - 09 - 01),
            date!(2026 - 10 - 29),
        ]
    );
    assert_eq!(trading_dates(&[]), []);
}

#[test]
fn a_day_whose_header_cannot_be_read_has_no_expiry_and_an_untrusted_axis() {
    let missing = broken("no_header");
    assert_eq!((missing.expiry_date(), missing.dte()), (None, None));
    assert!(missing.axis_untrusted());
    assert_eq!(
        missing.error(),
        Some(&DayError::FileRefused {
            file: "INDICES/NIFTY/2026-09-02.bin.zst".to_string(),
            error: FileError::NoHeader,
        })
    );
    let wrong_date = broken("date_mismatch");
    assert_eq!(wrong_date.expiry_date(), None);
    assert!(wrong_date.axis_untrusted());
    assert_eq!(wrong_date.error().map(DayError::kind), Some("file_refused"));
    for case in ["zstd_truncated", "unknown_schema", "underlying_mismatch"] {
        let day = broken(case);
        assert_eq!(day.expiry_date(), None, "{case}");
        assert!(day.axis_untrusted(), "{case}");
    }
}

#[test]
fn segments_that_disagree_give_no_expiry() {
    let day = broken("segments_disagree");
    assert_eq!(day.files.segments.len(), 2);
    assert_eq!((day.expiry_date(), day.dte()), (None, None));
    assert!(day.axis_untrusted());
    assert_eq!(day.error().map(DayError::kind), Some("segments_disagree"));
}

#[test]
fn a_day_whose_frames_are_refused_keeps_its_header_s_expiry() {
    let day = broken("torn_payload");
    assert_eq!(day.expiry_date(), Some(date!(2026 - 09 - 08)));
    assert_eq!(day.dte(), Some(6));
    assert!(!day.axis_untrusted());
}

#[test]
fn an_archive_without_indices_is_an_error() {
    let empty = tempfile::tempdir().unwrap();
    assert!(index_days(empty.path()).is_err());
}

#[test]
fn index_days_within_reads_only_the_range_and_names_every_underlying() {
    let archive = archive_copy(&ARCHIVE_FILES);
    let root = archive.path();
    take(root);
    let within = index_days_within(root, date!(2026 - 08 - 31), date!(2026 - 08 - 31)).unwrap();
    let found: Vec<_> = within.iter().map(identity).collect();
    assert_eq!(
        found,
        [
            ("BANKNIFTY", date!(2026 - 09 - 01)),
            ("NIFTY", date!(2026 - 08 - 31)),
        ]
    );
    let header = Count {
        opened: 1,
        headers: 1,
    };
    let read: Vec<(PathBuf, Count)> = take(root).into_iter().collect();
    let named = |path: &str| (PathBuf::from(path), header);
    assert_eq!(
        read,
        [
            named("INDICES/BANKNIFTY/2026-09-01.bin.zst"),
            named("INDICES/NIFTY/2026-08-31.bin.zst"),
            named("INDICES/NIFTY/2026-08-31.p2.bin.zst"),
        ]
    );
}
