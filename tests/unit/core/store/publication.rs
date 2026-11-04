use super::*;
use crate::store::manifest::Manifest;
use crate::store::manifest::tests::{LIMIT, PAYLOAD, facts, ok, source};
use std::fs;
use time::macros::date;

fn prepared(cache: &Path, date: Date, id: &str) -> (Build, DayManifest) {
    let (_, _, archive) = facts(&date.to_string());
    let build = ok(Build::begin(cache, &archive, date, id, LIMIT));
    let mut source = source(&date.to_string());
    for name in ["grid.bin", "ts_ms.col", "securities.bin", "ltp.col"] {
        let file = ok(build.write_file("INDICES/NIFTY", name, PAYLOAD));
        source.files.insert(name.to_string(), file);
    }
    let day = ok(DayManifest::new(
        date,
        1_793_245_600_000,
        BTreeMap::from([("INDICES/NIFTY".to_string(), source)]),
    ));
    (build, day)
}

fn lookup(cache: &Path, date: Date, trusted: bool) -> Result<Option<LocatedSource>, ManifestError> {
    let archive = crate::archive::support::fixtures().join("archive");
    ok(Catalog::open(cache, LIMIT)).lookup(date, "INDICES/NIFTY", &archive, trusted)
}

#[test]
fn only_a_complete_published_day_is_visible_with_deterministic_paths_and_metadata() {
    let cache = tempfile::tempdir().unwrap();
    let date = date!(2026 - 10 - 29);
    let (build, day) = prepared(cache.path(), date, "complete");
    assert!(ok(lookup(cache.path(), date, false)).is_none());
    let published = ok(build.publish(&day, Expected::Absent));
    let located = ok(lookup(cache.path(), date, false)).unwrap();
    assert_eq!(located.generation, published.generation);
    assert_eq!(located.manifest, day.sources["INDICES/NIFTY"]);
    assert_eq!(
        located.directory,
        cache
            .path()
            .join("v1/2026-10-29")
            .join(&published.generation)
            .join("index/NIFTY")
    );
    assert_eq!(fs::read(ok(located.file("ltp.col"))).unwrap(), PAYLOAD);
    assert!(!build.directory().exists());
    assert_eq!(published.generation, generation(&ok(day.encode(LIMIT))));
}

#[test]
fn missing_wrong_length_or_corrupt_artifacts_refuse_the_entire_day() {
    for bytes in [
        None,
        Some(&b"short"[..]),
        Some(&b"independent immutable payloae\n"[..]),
    ] {
        let cache = tempfile::tempdir().unwrap();
        let date = date!(2026 - 10 - 29);
        let (build, day) = prepared(cache.path(), date, "incomplete");
        let path = build.directory().join("index/NIFTY/ltp.col");
        match bytes {
            None => fs::remove_file(&path).unwrap(),
            Some(bytes) => fs::write(&path, bytes).unwrap(),
        }
        assert!(build.publish(&day, Expected::Absent).is_err());
        assert!(ok(lookup(cache.path(), date, false)).is_none());
        assert!(build.directory().exists());
    }
}

#[test]
fn source_count_provenance_or_foreign_date_refusal_cannot_create_an_index_entry() {
    for change in 0..3 {
        let cache = tempfile::tempdir().unwrap();
        let date = date!(2026 - 10 - 29);
        let (build, mut day) = prepared(cache.path(), date, "refused");
        match change {
            0 => day.sources.get_mut("INDICES/NIFTY").unwrap().frames += 1,
            1 => {
                day.sources.get_mut("INDICES/NIFTY").unwrap().provenance[0].compressed_sha256[0] ^=
                    1
            }
            _ => day.date = "2026-10-30".to_string(),
        }
        assert!(build.publish(&day, Expected::Absent).is_err());
        assert!(ok(lookup(cache.path(), date, false)).is_none());
    }
}

#[test]
fn an_incomplete_or_changed_published_source_hides_the_whole_indexed_day() {
    let cache = tempfile::tempdir().unwrap();
    let date = date!(2026 - 10 - 29);
    let (build, day) = prepared(cache.path(), date, "published");
    let published = ok(build.publish(&day, Expected::Absent));
    fs::write(
        cache
            .path()
            .join("v1")
            .join(date.to_string())
            .join(published.generation)
            .join("index/NIFTY/ltp.col"),
        b"corrupt",
    )
    .unwrap();
    assert!(lookup(cache.path(), date, false).is_err());
}

#[test]
fn conflicting_publications_leave_the_previous_index_and_generation_untouched() {
    let cache = tempfile::tempdir().unwrap();
    let date = date!(2026 - 10 - 29);
    let (first, day) = prepared(cache.path(), date, "first");
    let old = ok(first.publish(&day, Expected::Absent));
    let old_index = fs::read(cache.path().join("v1/manifest.json")).unwrap();
    let (other, mut new_day) = prepared(cache.path(), date, "other");
    new_day.built_at_ms += 1;
    assert_eq!(
        other
            .publish(&new_day, Expected::Absent)
            .unwrap_err()
            .kind(),
        "conflict"
    );
    assert_eq!(
        other
            .publish(&new_day, Expected::Current("b".repeat(64)))
            .unwrap_err()
            .kind(),
        "conflict"
    );
    assert_eq!(
        fs::read(cache.path().join("v1/manifest.json")).unwrap(),
        old_index
    );
    assert_eq!(
        ok(lookup(cache.path(), date, false)).unwrap().generation,
        old.generation
    );
    assert!(other.directory().exists());
}

#[test]
fn explicit_compare_and_swap_replacement_retains_the_old_complete_tree() {
    let cache = tempfile::tempdir().unwrap();
    let date = date!(2026 - 10 - 29);
    let (first, day) = prepared(cache.path(), date, "first");
    let old = ok(first.publish(&day, Expected::Absent));
    let old_path = ok(ok(lookup(cache.path(), date, false))
        .unwrap()
        .file("ltp.col"));
    let (other, mut new_day) = prepared(cache.path(), date, "other");
    new_day.built_at_ms += 1;
    let new = ok(other.publish(&new_day, Expected::Current(old.generation.clone())));
    assert_ne!(new.generation, old.generation);
    assert_eq!(
        ok(lookup(cache.path(), date, false)).unwrap().generation,
        new.generation
    );
    assert_eq!(fs::read(old_path).unwrap(), PAYLOAD);
}

#[test]
fn concurrent_updates_preserve_both_days_and_unknown_index_fields() {
    let cache = tempfile::tempdir().unwrap();
    let a = date!(2026 - 10 - 29);
    let b = date!(2026 - 08 - 27);
    let (first, day_a) = prepared(cache.path(), a, "one");
    let (second, day_b) = prepared(cache.path(), b, "two");
    std::thread::scope(|scope| {
        let left = scope.spawn(|| first.publish(&day_a, Expected::Absent));
        let right = scope.spawn(|| second.publish(&day_b, Expected::Absent));
        ok(left.join().unwrap());
        ok(right.join().unwrap());
    });
    assert!(ok(lookup(cache.path(), a, false)).is_some());
    assert!(ok(lookup(cache.path(), b, true)).is_some());
    let path = cache.path().join("v1/manifest.json");
    let mut index = ok(Manifest::decode(&fs::read(&path).unwrap(), LIMIT));
    index
        .extra
        .insert("future".to_string(), serde_json::json!({"keep":true}));
    index
        .days
        .get_mut(&a.to_string())
        .unwrap()
        .extra
        .insert("future_entry".to_string(), serde_json::json!(7));
    fs::write(&path, ok(index.encode(LIMIT))).unwrap();
    let (third, mut updated) = prepared(cache.path(), b, "three");
    updated.built_at_ms += 1;
    let current = index.days[&b.to_string()].generation.clone();
    ok(third.publish(&updated, Expected::Current(current)));
    let after = ok(Manifest::decode(&fs::read(path).unwrap(), LIMIT));
    assert_eq!(after.extra, index.extra);
    assert_eq!(after.days[&a.to_string()], index.days[&a.to_string()]);
}

#[test]
fn untrusted_sources_require_explicit_opt_in_without_repairing_the_flag() {
    let cache = tempfile::tempdir().unwrap();
    let date = date!(2026 - 08 - 27);
    let (build, day) = prepared(cache.path(), date, "untrusted");
    ok(build.publish(&day, Expected::Absent));
    assert_eq!(
        lookup(cache.path(), date, false).unwrap_err().kind(),
        "untrusted"
    );
    assert!(
        ok(lookup(cache.path(), date, true))
            .unwrap()
            .manifest
            .axis_untrusted
    );
}

#[path = "publication_failures.rs"]
mod failures;

#[path = "publication_sources.rs"]
mod sources;
