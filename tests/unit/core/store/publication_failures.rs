use super::*;

#[test]
fn a_post_commit_sync_failure_is_reported_as_uncertain_not_as_a_pre_commit_failure() {
    let cache = tempfile::tempdir().unwrap();
    let date = date!(2026 - 10 - 29);
    let (build, day) = prepared(cache.path(), date, "committed");
    let result = build.publish_with(&day, Expected::Absent, &mut |at| {
        if at == Phase::Committed {
            Err(std::io::Error::other("directory sync failed"))
        } else {
            Ok(())
        }
    });
    assert_eq!(result.unwrap_err().kind(), "committed_uncertain");
    assert!(ok(lookup(cache.path(), date, false)).is_some());
}

#[test]
fn failures_before_the_atomic_index_commit_keep_old_usable_state_intact() {
    for phase in [
        Phase::BeforeGeneration,
        Phase::AfterGeneration,
        Phase::BeforeIndex,
    ] {
        let cache = tempfile::tempdir().unwrap();
        let date = date!(2026 - 10 - 29);
        let (first, day) = prepared(cache.path(), date, "first");
        let old = ok(first.publish(&day, Expected::Absent));
        let old_index = fs::read(cache.path().join("v1/manifest.json")).unwrap();
        let (build, mut day) = prepared(cache.path(), date, "failed");
        day.built_at_ms += 1;
        let failure =
            build.publish_with(&day, Expected::Current(old.generation.clone()), &mut |at| {
                if at == phase {
                    Err(std::io::Error::other("simulated crash"))
                } else {
                    Ok(())
                }
            });
        assert!(failure.is_err());
        assert_eq!(
            fs::read(cache.path().join("v1/manifest.json")).unwrap(),
            old_index
        );
        assert_eq!(
            ok(lookup(cache.path(), date, false)).unwrap().generation,
            old.generation
        );
    }
}

#[test]
fn abandoned_builds_and_complete_but_unindexed_generations_are_never_adopted() {
    let cache = tempfile::tempdir().unwrap();
    let date = date!(2026 - 10 - 29);
    let (build, day) = prepared(cache.path(), date, "orphan");
    assert!(ok(lookup(cache.path(), date, false)).is_none());
    let result = build.publish_with(&day, Expected::Absent, &mut |at| {
        if at == Phase::AfterGeneration {
            Err(std::io::Error::other("crash"))
        } else {
            Ok(())
        }
    });
    assert!(result.is_err());
    assert!(ok(lookup(cache.path(), date, false)).is_none());
    assert!(
        cache
            .path()
            .join("v1/2026-10-29")
            .join(generation(&ok(day.encode(LIMIT))))
            .exists()
    );
}

#[test]
fn unfamiliar_generation_paths_indexes_and_undeclared_files_are_not_overwritten() {
    let cache = tempfile::tempdir().unwrap();
    let date = date!(2026 - 10 - 29);
    let (build, day) = prepared(cache.path(), date, "foreign");
    let destination = cache
        .path()
        .join("v1/2026-10-29")
        .join(generation(&ok(day.encode(LIMIT))));
    fs::create_dir_all(&destination).unwrap();
    fs::write(destination.join("unfamiliar"), b"keep").unwrap();
    assert!(build.publish(&day, Expected::Absent).is_err());
    assert_eq!(fs::read(destination.join("unfamiliar")).unwrap(), b"keep");
    fs::write(cache.path().join("v1/manifest.json"), b"foreign format").unwrap();
    assert!(build.publish(&day, Expected::Absent).is_err());
    assert_eq!(
        fs::read(cache.path().join("v1/manifest.json")).unwrap(),
        b"foreign format"
    );
    let other = tempfile::tempdir().unwrap();
    let (build, day) = prepared(other.path(), date, "extra");
    fs::write(
        build.directory().join("index/NIFTY/unfamiliar.col"),
        b"keep",
    )
    .unwrap();
    assert!(build.publish(&day, Expected::Absent).is_err());
    assert_eq!(
        fs::read(build.directory().join("index/NIFTY/unfamiliar.col")).unwrap(),
        b"keep"
    );
}

#[test]
fn traversal_foreign_sources_duplicate_builds_and_archive_cache_aliases_are_refused() {
    let cache = tempfile::tempdir().unwrap();
    let (build, _) = prepared(cache.path(), date!(2026 - 10 - 29), "safe");
    for source in ["../other", "INDICES/../NIFTY", "STOCKS/other", "/STOCKS"] {
        assert!(build.write_file(source, "ltp.col", PAYLOAD).is_err());
    }
    for name in [
        "../other.col",
        "/other.col",
        "manifest.json",
        "a/other.col",
        ".env",
    ] {
        assert!(build.write_file("INDICES/NIFTY", name, PAYLOAD).is_err());
    }
    assert!(
        Build::begin(
            cache.path(),
            &build.archive,
            date!(2026 - 10 - 29),
            "safe",
            LIMIT
        )
        .is_err()
    );
    for id in ["../bad", "/bad", "bad/part", ""] {
        assert!(
            Build::begin(
                cache.path(),
                &build.archive,
                date!(2026 - 10 - 29),
                id,
                LIMIT
            )
            .is_err()
        );
    }
    let private_archive = tempfile::tempdir().unwrap();
    assert_eq!(
        Build::begin(
            private_archive.path(),
            private_archive.path(),
            date!(2026 - 10 - 29),
            "bad",
            LIMIT
        )
        .unwrap_err()
        .kind(),
        "invalid"
    );
    assert_eq!(fs::read_dir(private_archive.path()).unwrap().count(), 0);
}

#[test]
fn symlinks_cannot_escape_the_owned_cache_or_replace_a_declared_artifact() {
    use std::os::unix::fs::symlink;
    let cache = tempfile::tempdir().unwrap();
    let foreign = tempfile::tempdir().unwrap();
    symlink(foreign.path(), cache.path().join("v1")).unwrap();
    let (build, day) = prepared(cache.path(), date!(2026 - 10 - 29), "linked");
    assert!(build.publish(&day, Expected::Absent).is_err());
    assert_eq!(fs::read_dir(foreign.path()).unwrap().count(), 0);
    let cache = tempfile::tempdir().unwrap();
    let (build, day) = prepared(cache.path(), date!(2026 - 10 - 29), "artifact");
    let file = build.directory().join("index/NIFTY/ltp.col");
    let outside = foreign.path().join("payload");
    fs::write(&outside, PAYLOAD).unwrap();
    fs::remove_file(&file).unwrap();
    symlink(&outside, &file).unwrap();
    assert!(build.publish(&day, Expected::Absent).is_err());
    assert_eq!(fs::read(outside).unwrap(), PAYLOAD);
}
