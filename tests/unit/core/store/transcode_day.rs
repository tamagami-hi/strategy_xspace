use super::*;
use crate::archive::support::fixtures;
use crate::registry::log::read_log;
use crate::store::codec::Codec;
use crate::store::column::Encoding;
use crate::store::layout::Orientation;
use crate::store::manifest::tests::LIMIT;
use crate::store::publication::{Build, Catalog};
use std::fs;
use std::path::Path;
use time::macros::date;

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
    let registry = read_log(&fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap());
    let job = Job {
        build: &build,
        encoding: ENCODING,
        limit: 64 * 1024 * 1024,
        stop: &|| false,
    };
    transcode_day(&job, &registry.registry, 1_793_245_600_000, expected)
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
