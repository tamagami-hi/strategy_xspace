use super::*;
use crate::archive::chain::axes::scan_day_axes;
use crate::archive::support::{day, day_files, fixtures};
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
    let grid = SourceGrid::chain(&axes, LIMIT).unwrap();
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
    ["grid.bin", "ts_ms.col", "keys.bin", "ltp.col"]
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
    assert_eq!(manifest.slots as usize, grid.keys().len());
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
    manifest.slots = 0;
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
    for missing in ["grid.bin", "ts_ms.col", "keys.bin"] {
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
fn slots_must_equal_the_key_table() {
    let (grid, provenance, _) = facts("2026-10-29");
    let manifest = ok(SourceManifest::new(
        &grid,
        provenance,
        artifact_files(),
        grid.len() as u64,
    ));
    assert!(manifest.slots > 0);
    assert_eq!(ok(manifest.validate_grid(&grid)), ());
    for slots in [manifest.slots - 1, manifest.slots + 1] {
        let mut other = manifest.clone();
        other.slots = slots;
        assert_eq!(other.validate_grid(&grid).unwrap_err().kind(), "invalid");
    }
}

#[test]
fn a_schema_one_day_is_refused_by_name() {
    let day = ok(DayManifest::new(
        date!(2026 - 10 - 29),
        1,
        BTreeMap::from([("INDICES/NIFTY".to_string(), source("2026-10-29"))]),
    ));
    assert_eq!(day.ssp_schema, 2);
    let mut old = day;
    old.ssp_schema = 1;
    let error = old.validate().unwrap_err();
    assert!(matches!(error, ManifestError::Unsupported(1)), "{error:?}");
    assert_eq!(error.kind(), "schema");
    assert_eq!(error.to_string(), "unsupported manifest schema 1");
    let mut bytes = serde_json::to_vec(&old).unwrap();
    bytes.push(b'\n');
    let read: Result<DayManifest, _> = crate::store::manifest_io::decode(&bytes, LIMIT);
    assert_eq!(ok(read).validate().unwrap_err().kind(), "schema");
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
fn version_two_index_bytes_are_deterministic_and_additions_round_trip() {
    let bytes = b"{\"ssp_schema\":2,\"days\":{}}\n";
    let manifest = ok(Manifest::decode(bytes, LIMIT));
    assert_eq!(ok(manifest.encode(LIMIT)), bytes);
    assert_eq!(ok(Manifest::default().encode(LIMIT)), bytes);
    let bytes = b"{\"ssp_schema\":2,\"days\":{},\"future\":{\"exact\":18446744073709551615}}\n";
    let manifest = ok(Manifest::decode(bytes, LIMIT));
    assert_eq!(ok(manifest.encode(LIMIT)), bytes);
}

#[test]
fn unsupported_duplicate_or_aliased_index_entries_are_refused() {
    assert_eq!(
        Manifest::decode(b"{\"ssp_schema\":1,\"days\":{}}", LIMIT)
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
        let bytes = format!("{{\"ssp_schema\":2,\"days\":{{{days}}}}}");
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
            Manifest::decode(b"{\"ssp_schema\":2,\"days\":{}}", limit)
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
    axes.fingerprint ^= 1;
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
