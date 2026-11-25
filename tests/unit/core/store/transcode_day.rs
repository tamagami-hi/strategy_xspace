use super::*;
use crate::archive::support::fixtures;
use crate::registry::log::read_log;
use crate::registry::table::Registry;
use crate::store::codec::Codec;
use crate::store::column::Encoding;
use crate::store::layout::Orientation;
use crate::store::manifest::tests::LIMIT;
use crate::store::publication::{Build, Catalog};
use std::fs::{self, File};
use std::path::Path;
use std::time::{Duration, SystemTime};
use time::Date;
use time::macros::date;

const DAY: Date = date!(2026 - 10 - 29);
const ENCODING: Encoding = Encoding {
    capacity: 1024,
    orientation: Orientation::SecurityMajor,
    codec: Codec::Lz4,
};

fn combined_archive() -> tempfile::TempDir {
    let archive = tempfile::tempdir().unwrap();
    for (root, relative) in [
        ("archive", "INDICES/NIFTY/2026-10-29.bin.zst"),
        ("matrix", "INDICES_FnO/2026-10-29.bin.zst"),
        ("matrix", "STOCKS/2026-10-29.bin.zst"),
        ("matrix", "STOCKS/2026-10-29.p2.bin.zst"),
    ] {
        let path = archive.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::copy(fixtures().join(root).join(relative), path).unwrap();
    }
    let unclassified = archive.path().join("INDICES/MYSTERY");
    fs::create_dir_all(&unclassified).unwrap();
    fs::copy(
        fixtures().join("archive/INDICES/NIFTY/2026-10-29.bin.zst"),
        unclassified.join("2026-10-29.bin.zst"),
    )
    .unwrap();
    archive
}

fn transcode(
    cache: &Path,
    archive: &Path,
    id: &str,
    expected: Expected,
) -> Result<Published, TranscodeError> {
    let build = Build::begin(cache, archive, date!(2026 - 10 - 29), id, LIMIT)?;
    let job = Job {
        build: &build,
        encoding: ENCODING,
        limit: 64 * 1024 * 1024,
        stop: &|| false,
    };
    transcode_day(&job, &registry(), 1_793_245_600_000, expected)
}

#[test]
fn a_day_publishes_every_classified_source_and_leaves_out_an_unclassified_index() {
    let (archive, cache) = (combined_archive(), tempfile::tempdir().unwrap());
    transcode(cache.path(), archive.path(), "whole", Expected::Absent).unwrap();
    let catalog = Catalog::open(cache.path(), LIMIT).unwrap();
    let date = date!(2026 - 10 - 29);
    let found = |source: &str| catalog.lookup(date, source, archive.path(), false).unwrap();
    let chain = found("INDICES/NIFTY").unwrap();
    let matrix = found("INDICES_FnO").unwrap();
    assert!(found("STOCKS").is_some());
    assert!(found("INDICES/MYSTERY").is_none());
    assert_ne!(chain.directory, matrix.directory);
    assert!(chain.manifest.ids.contains(&1) && matrix.manifest.ids.contains(&1));
    assert_ne!(
        chain.manifest.first_timestamp_ms,
        matrix.manifest.first_timestamp_ms
    );
}

#[test]
fn a_second_build_needs_the_current_generation_and_gives_the_same_generation_bytes() {
    let (archive, cache) = (combined_archive(), tempfile::tempdir().unwrap());
    let first = transcode(cache.path(), archive.path(), "first", Expected::Absent).unwrap();
    let refused = transcode(cache.path(), archive.path(), "again", Expected::Absent);
    assert_eq!(refused.unwrap_err().kind(), "manifest");
    let other = tempfile::tempdir().unwrap();
    let same = transcode(other.path(), archive.path(), "other", Expected::Absent).unwrap();
    assert_eq!(same.generation, first.generation);
}

#[test]
fn a_refused_source_fails_the_day_and_publishes_nothing() {
    let (archive, cache) = (combined_archive(), tempfile::tempdir().unwrap());
    fs::write(
        archive.path().join("STOCKS/2026-10-29.p2.bin.zst"),
        b"not a zstd file",
    )
    .unwrap();
    let result = transcode(cache.path(), archive.path(), "refused", Expected::Absent);
    assert!(result.is_err());
    assert!(!cache.path().join("v1/manifest.json").exists());
}

fn registry() -> Registry {
    read_log(&fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap()).registry
}

fn due(cache: &Path, archive: &Path) -> Option<Expected> {
    let catalog = Catalog::open(cache, LIMIT).unwrap();
    catalog.due(DAY, archive, &registry()).unwrap()
}

fn incomplete(cache: &Path, archive: &Path) -> Vec<Date> {
    let catalog = Catalog::open(cache, LIMIT).unwrap();
    catalog.incomplete(&registry(), archive).unwrap()
}

fn is_current(expected: Option<Expected>, generation: &str) -> bool {
    matches!(expected, Some(Expected::Current(found)) if found == generation)
}

#[test]
fn a_day_is_due_until_stored_and_not_again_while_its_source_stands() {
    let (archive, cache) = (combined_archive(), tempfile::tempdir().unwrap());
    assert!(matches!(
        due(cache.path(), archive.path()),
        Some(Expected::Absent)
    ));
    transcode(cache.path(), archive.path(), "first", Expected::Absent).unwrap();
    assert!(due(cache.path(), archive.path()).is_none());
}

#[test]
fn a_replaced_file_or_a_new_segment_makes_the_day_due_against_its_generation() {
    let (archive, cache) = (combined_archive(), tempfile::tempdir().unwrap());
    let first = transcode(cache.path(), archive.path(), "first", Expected::Absent).unwrap();
    let stocks = archive.path().join("STOCKS/2026-10-29.p2.bin.zst");
    let later = SystemTime::now() + Duration::from_secs(60);
    File::options()
        .write(true)
        .open(&stocks)
        .unwrap()
        .set_modified(later)
        .unwrap();
    assert!(is_current(
        due(cache.path(), archive.path()),
        &first.generation
    ));
    let other = combined_archive();
    let cache = tempfile::tempdir().unwrap();
    let first = transcode(cache.path(), other.path(), "first", Expected::Absent).unwrap();
    fs::copy(
        other.path().join("STOCKS/2026-10-29.p2.bin.zst"),
        other.path().join("STOCKS/2026-10-29.p3.bin.zst"),
    )
    .unwrap();
    assert!(is_current(
        due(cache.path(), other.path()),
        &first.generation
    ));
}

#[test]
fn a_stored_file_of_the_wrong_length_makes_the_day_due() {
    let (archive, cache) = (combined_archive(), tempfile::tempdir().unwrap());
    let first = transcode(cache.path(), archive.path(), "first", Expected::Absent).unwrap();
    let tree = cache.path().join("v1/2026-10-29").join(&first.generation);
    fs::write(tree.join("index/NIFTY/ltp.col"), b"short").unwrap();
    assert!(is_current(
        due(cache.path(), archive.path()),
        &first.generation
    ));
}

#[test]
fn a_rebuild_against_the_expected_generation_replaces_a_changed_day() {
    let (archive, cache) = (combined_archive(), tempfile::tempdir().unwrap());
    let first = transcode(cache.path(), archive.path(), "first", Expected::Absent).unwrap();
    let nifty = archive.path().join("INDICES/NIFTY/2026-10-29.bin.zst");
    let later = SystemTime::now() + Duration::from_secs(60);
    File::options()
        .write(true)
        .open(&nifty)
        .unwrap()
        .set_modified(later)
        .unwrap();
    let catalog = Catalog::open(cache.path(), LIMIT).unwrap();
    let source = "INDICES/NIFTY";
    assert_eq!(
        catalog
            .locate(DAY, source, archive.path(), false)
            .unwrap_err()
            .kind(),
        "changed"
    );
    let expected = due(cache.path(), archive.path()).unwrap();
    let second = transcode(cache.path(), archive.path(), "second", expected).unwrap();
    assert_ne!(second.generation, first.generation);
    assert!(due(cache.path(), archive.path()).is_none());
    let found = catalog.locate(DAY, source, archive.path(), false).unwrap();
    assert_eq!(found.unwrap().generation, second.generation);
    let enforced = catalog.enforce(u64::MAX).unwrap();
    assert!(enforced.evicted.is_empty());
    let tree = cache.path().join("v1/2026-10-29");
    assert!(!tree.join(&first.generation).exists());
    assert!(tree.join(&second.generation).exists());
}

#[test]
fn a_source_that_arrives_after_the_day_was_stored_makes_it_due_and_joins_it() {
    let (archive, cache) = (combined_archive(), tempfile::tempdir().unwrap());
    let (stocks, aside) = (archive.path().join("STOCKS"), tempfile::tempdir().unwrap());
    let aside = aside.path().join("STOCKS");
    fs::rename(&stocks, &aside).unwrap();
    let first = transcode(cache.path(), archive.path(), "first", Expected::Absent).unwrap();
    assert!(due(cache.path(), archive.path()).is_none());
    fs::rename(&aside, &stocks).unwrap();
    let expected = due(cache.path(), archive.path());
    assert!(matches!(&expected, Some(Expected::Current(found)) if *found == first.generation));
    let second = transcode(cache.path(), archive.path(), "second", expected.unwrap()).unwrap();
    assert_ne!(second.generation, first.generation);
    assert!(due(cache.path(), archive.path()).is_none());
    let catalog = Catalog::open(cache.path(), LIMIT).unwrap();
    let found = catalog
        .locate(DAY, "STOCKS", archive.path(), false)
        .unwrap();
    assert_eq!(found.unwrap().generation, second.generation);
}

#[test]
fn a_stored_day_is_incomplete_while_a_registered_source_the_archive_holds_is_missing() {
    let (archive, cache) = (combined_archive(), tempfile::tempdir().unwrap());
    assert!(incomplete(cache.path(), archive.path()).is_empty());
    let (stocks, aside) = (archive.path().join("STOCKS"), tempfile::tempdir().unwrap());
    let aside = aside.path().join("STOCKS");
    fs::rename(&stocks, &aside).unwrap();
    let first = transcode(cache.path(), archive.path(), "first", Expected::Absent).unwrap();
    assert!(incomplete(cache.path(), archive.path()).is_empty());
    fs::rename(&aside, &stocks).unwrap();
    assert_eq!(incomplete(cache.path(), archive.path()), [DAY]);
    let evicted = tempfile::tempdir().unwrap();
    transcode(evicted.path(), archive.path(), "other", Expected::Absent).unwrap();
    let catalog = Catalog::open(evicted.path(), LIMIT).unwrap();
    catalog.evict(&[DAY]).unwrap();
    assert!(incomplete(evicted.path(), archive.path()).is_empty());
    let expected = Expected::Current(first.generation);
    transcode(cache.path(), archive.path(), "second", expected).unwrap();
    assert!(incomplete(cache.path(), archive.path()).is_empty());
}

#[test]
fn a_source_the_registry_does_not_hold_neither_makes_a_day_due_nor_stops_another_from_joining() {
    let (archive, cache) = (combined_archive(), tempfile::tempdir().unwrap());
    let (stocks, aside) = (archive.path().join("STOCKS"), tempfile::tempdir().unwrap());
    let aside = aside.path().join("STOCKS");
    fs::rename(&stocks, &aside).unwrap();
    let first = transcode(cache.path(), archive.path(), "first", Expected::Absent).unwrap();
    let unregistered = archive.path().join("INDICES/BANKNIFTY");
    fs::create_dir_all(&unregistered).unwrap();
    fs::write(unregistered.join("2026-10-29.bin.zst"), b"refused").unwrap();
    assert!(due(cache.path(), archive.path()).is_none());
    assert!(incomplete(cache.path(), archive.path()).is_empty());
    fs::rename(&aside, &stocks).unwrap();
    assert_eq!(incomplete(cache.path(), archive.path()), [DAY]);
    let expected = due(cache.path(), archive.path());
    assert!(is_current(expected, &first.generation));
    let expected = Expected::Current(first.generation);
    transcode(cache.path(), archive.path(), "second", expected).unwrap();
    assert!(due(cache.path(), archive.path()).is_none());
    let catalog = Catalog::open(cache.path(), LIMIT).unwrap();
    let found = |source| catalog.locate(DAY, source, archive.path(), false).unwrap();
    assert!(found("STOCKS").is_some());
    assert!(found("INDICES/BANKNIFTY").is_none());
}

#[test]
fn a_stored_day_that_cannot_be_read_is_left_out_of_the_incomplete_ones() {
    let (archive, cache) = (combined_archive(), tempfile::tempdir().unwrap());
    let (stocks, aside) = (archive.path().join("STOCKS"), tempfile::tempdir().unwrap());
    let aside = aside.path().join("STOCKS");
    fs::rename(&stocks, &aside).unwrap();
    let first = transcode(cache.path(), archive.path(), "first", Expected::Absent).unwrap();
    fs::rename(&aside, &stocks).unwrap();
    let day = cache.path().join("v1/2026-10-29").join(&first.generation);
    fs::write(day.join("day.json"), b"{}").unwrap();
    assert!(incomplete(cache.path(), archive.path()).is_empty());
}
