use super::*;
use crate::archive::chain::axes::scan_day_axes;
use crate::archive::support::{day, day_files, fixtures};
use crate::registry::log::read_log;
use crate::store::provenance::modified_ns;
use aws_lc_rs::digest::{SHA256, digest};
use std::fs;
use time::macros::date;

pub(crate) const LIMIT: usize = 1024 * 1024;
pub(crate) const PAYLOAD: &[u8] = b"independent immutable payload\n";

pub(crate) fn ok<T: std::fmt::Debug>(result: Result<T, ManifestError>) -> T {
    assert!(result.is_ok(), "manifest operation refused: {result:?}");
    result.unwrap()
}

pub(crate) fn facts(date: &str) -> (SourceGrid, Vec<Provenance>, std::path::PathBuf) {
    let written = day("archive", "NIFTY", date);
    let files = day_files(written);
    let axes = scan_day_axes(&files);
    let log = fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap();
    let registry = read_log(&log).registry;
    let grid = SourceGrid::chain(&axes, &registry, LIMIT).unwrap();
    let archive = fixtures().join("archive");
    let provenance = files
        .segments
        .iter()
        .zip(&axes.scan().segments)
        .map(|(file, scan)| ok(Provenance::capture(&archive, file, scan)))
        .collect();
    (grid, provenance, archive)
}

pub(crate) fn artifact() -> Artifact {
    Artifact {
        bytes: PAYLOAD.len() as u64,
        sha256: digest(&SHA256, PAYLOAD).as_ref().try_into().unwrap(),
        extra: BTreeMap::new(),
    }
}

pub(crate) fn artifact_files() -> BTreeMap<String, Artifact> {
    ["grid.bin", "ts_ms.col", "securities.bin", "ltp.col"]
        .into_iter()
        .map(|name| (name.to_string(), artifact()))
        .collect()
}

pub(crate) fn source(date: &str) -> SourceManifest {
    let (grid, provenance, _) = facts(date);
    ok(SourceManifest::new(
        &grid,
        provenance,
        artifact_files(),
        grid.len() as u64,
    ))
}

#[test]
fn manifest_metadata_binds_the_existing_grid_and_exact_archive_provenance() {
    let (grid, provenance, _) = facts("2026-10-29");
    let manifest = ok(SourceManifest::new(
        &grid,
        provenance.clone(),
        artifact_files(),
        3,
    ));
    assert_eq!(manifest.frames, 3);
    assert_eq!(manifest.ids, grid.ids());
    assert_eq!(manifest.first_timestamp_ms, Some(1_793_245_500_500));
    assert_eq!(manifest.last_timestamp_ms, Some(1_793_245_502_500));
    assert_eq!(manifest.provenance, provenance);
    assert_eq!(manifest.grid_sha256, grid_digest(&grid));
    assert!(!manifest.axis_untrusted);
    assert_eq!(
        ok(manifest.validate("INDICES/NIFTY", date!(2026 - 10 - 29))),
        ()
    );
    let untrusted = source("2026-08-27");
    assert!(untrusted.axis_untrusted);
}

#[test]
fn wrong_emitted_or_provenance_counts_cannot_be_marked_complete() {
    let (grid, mut provenance, _) = facts("2026-10-29");
    let files = artifact_files;
    assert_eq!(
        SourceManifest::new(&grid, provenance.clone(), files(), 2)
            .unwrap_err()
            .kind(),
        "invalid"
    );
    provenance[0].valid_frames += 1;
    assert_eq!(
        SourceManifest::new(&grid, provenance, files(), 3)
            .unwrap_err()
            .kind(),
        "invalid"
    );
    let mut manifest = source("2026-10-29");
    manifest.refused += 1;
    assert_eq!(
        manifest
            .validate("INDICES/NIFTY", date!(2026 - 10 - 29))
            .unwrap_err()
            .kind(),
        "invalid"
    );
}

#[test]
fn source_metadata_requires_all_declared_identities_and_an_artifact_set() {
    let (grid, provenance, _) = facts("2026-10-29");
    assert_eq!(
        SourceManifest::new(&grid, provenance.clone(), BTreeMap::new(), 3)
            .unwrap_err()
            .kind(),
        "invalid"
    );
    let mut manifest = source("2026-10-29");
    manifest.ids.swap(0, 1);
    assert_eq!(
        manifest
            .validate("INDICES/NIFTY", date!(2026 - 10 - 29))
            .unwrap_err()
            .kind(),
        "invalid"
    );
    let mut manifest = source("2026-08-27");
    manifest.axis_untrusted = false;
    assert_eq!(
        manifest
            .validate("INDICES/NIFTY", date!(2026 - 08 - 27))
            .unwrap_err()
            .kind(),
        "invalid"
    );
}

#[test]
fn omitting_any_required_grid_time_or_security_artifact_refuses_completeness() {
    for missing in ["grid.bin", "ts_ms.col", "securities.bin"] {
        let mut manifest = source("2026-10-29");
        manifest.files.remove(missing);
        let result = manifest.validate("INDICES/NIFTY", date!(2026 - 10 - 29));
        assert!(
            matches!(result, Err(ManifestError::Invalid(_))),
            "missing {missing} was accepted: {result:?}"
        );
    }
}

#[test]
fn metadata_paths_cannot_alias_another_source_date_or_parent() {
    let manifest = source("2026-10-29");
    for (qualifier, date) in [
        ("INDICES/BANKNIFTY", date!(2026 - 10 - 29)),
        ("INDICES/NIFTY", date!(2026 - 10 - 30)),
        ("../NIFTY", date!(2026 - 10 - 29)),
    ] {
        assert_eq!(
            manifest.validate(qualifier, date).unwrap_err().kind(),
            "invalid"
        );
    }
    for name in [
        "../ltp.col",
        "/ltp.col",
        "sub/ltp.col",
        "manifest.json",
        ".env",
        "LTP.col",
    ] {
        let mut manifest = manifest.clone();
        manifest.files = BTreeMap::from([(name.to_string(), artifact())]);
        assert_eq!(
            manifest
                .validate("INDICES/NIFTY", date!(2026 - 10 - 29))
                .unwrap_err()
                .kind(),
            "invalid"
        );
    }
}

#[test]
fn version_one_index_bytes_are_deterministic_and_additions_round_trip() {
    let bytes = b"{\"ssp_schema\":1,\"days\":{}}\n";
    let manifest = ok(Manifest::decode(bytes, LIMIT));
    assert_eq!(ok(manifest.encode(LIMIT)), bytes);
    let bytes = b"{\"ssp_schema\":1,\"days\":{},\"future\":{\"exact\":18446744073709551615}}\n";
    let manifest = ok(Manifest::decode(bytes, LIMIT));
    assert_eq!(ok(manifest.encode(LIMIT)), bytes);
}

#[test]
fn unsupported_duplicate_or_aliased_index_entries_are_refused() {
    assert_eq!(
        Manifest::decode(b"{\"ssp_schema\":2,\"days\":{}}", LIMIT)
            .unwrap_err()
            .kind(),
        "schema"
    );
    let generation = "a".repeat(64);
    for days in [
        format!("\"../2026-10-29\":{{\"generation\":\"{generation}\"}}"),
        "\"2026-10-29\":{\"generation\":\"../other\"}".to_string(),
        format!(
            "\"2026-10-29\":{{\"generation\":\"{generation}\"}},\"2026-10-29\":{{\"generation\":\"{generation}\"}}"
        ),
    ] {
        let bytes = format!("{{\"ssp_schema\":1,\"days\":{{{days}}}}}");
        assert_eq!(
            Manifest::decode(bytes.as_bytes(), LIMIT)
                .unwrap_err()
                .kind(),
            "invalid"
        );
    }
}

#[test]
fn explicit_metadata_byte_limits_do_not_become_a_cache_budget_default() {
    for limit in [0, crate::store::layout::SYSTEM_JOB_BYTES + 1] {
        assert_eq!(
            Manifest::decode(b"{\"ssp_schema\":1,\"days\":{}}", limit)
                .unwrap_err()
                .kind(),
            "limit"
        );
    }
}

#[test]
fn provenance_refuses_a_changed_raw_fingerprint_or_a_refused_scan() {
    let files = day_files(day("archive", "NIFTY", "2026-10-29"));
    let mut axes = scan_day_axes(&files).scan().segments[0].clone();
    axes.fingerprint[0] ^= 1;
    assert_eq!(
        Provenance::capture(&fixtures().join("archive"), &files.segments[0], &axes)
            .unwrap_err()
            .kind(),
        "changed"
    );
    let files = day_files(day("broken/zstd_truncated", "NIFTY", "2026-09-02"));
    let scan = scan_day_axes(&files);
    assert_eq!(
        Provenance::capture(
            &fixtures().join("broken/zstd_truncated"),
            &files.segments[0],
            &scan.scan().segments[0]
        )
        .unwrap_err()
        .kind(),
        "invalid"
    );
}

#[test]
fn provenance_detects_changes_and_missing_archive_files_without_writing_them() {
    let (_, provenance, archive) = facts("2026-10-29");
    let copy = tempfile::tempdir().unwrap();
    let path = copy.path().join(&provenance[0].relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::copy(archive.join(&provenance[0].relative), &path).unwrap();
    let mut current = provenance[0].clone();
    current.modified_ns = modified_ns(&fs::metadata(&path).unwrap()).unwrap();
    assert_eq!(ok(current.verify(copy.path())), ());
    let mut bytes = fs::read(&path).unwrap();
    bytes[0] ^= 1;
    fs::write(&path, bytes).unwrap();
    current.modified_ns = modified_ns(&fs::metadata(&path).unwrap()).unwrap();
    assert_eq!(current.verify(copy.path()).unwrap_err().kind(), "changed");
    assert!(
        provenance[0]
            .verify(tempfile::tempdir().unwrap().path())
            .is_err()
    );
}
