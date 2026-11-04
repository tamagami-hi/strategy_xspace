use crate::process::run_to_exit;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};

const BINARY: &str = env!("CARGO_BIN_EXE_ssp-app");

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/fixtures")
}

fn copied(root: &Path) -> (PathBuf, PathBuf) {
    let archive = root.join("archive");
    for (from, relative) in [
        ("archive", "INDICES/NIFTY/2026-08-31.bin.zst"),
        ("archive", "INDICES/NIFTY/2026-08-31.p2.bin.zst"),
        ("archive", "INDICES/NIFTY/2026-10-29.bin.zst"),
        ("matrix", "INDICES_FnO/2026-10-29.bin.zst"),
        ("matrix", "STOCKS/2026-10-29.bin.zst"),
        ("matrix", "STOCKS/2026-10-29.p2.bin.zst"),
    ] {
        let path = archive.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::copy(fixtures().join(from).join(relative), path).unwrap();
    }
    let registry = root.join("registry");
    fs::create_dir_all(&registry).unwrap();
    fs::copy(
        fixtures().join("registry/registry.v1.matrix.log"),
        registry.join("registry.v1.log"),
    )
    .unwrap();
    (archive, registry)
}

fn check(archive: &Path, registry: &Path, cache: &Path, to: &str) -> (Option<i32>, Value, String) {
    let (archive, registry, cache) = (
        archive.display().to_string(),
        registry.display().to_string(),
        cache.display().to_string(),
    );
    let output = run_to_exit(
        BINARY,
        &[
            "check",
            "store",
            "--archive",
            &archive,
            "--registry",
            &registry,
            "--cache",
            &cache,
            "--underlying",
            "NIFTY",
            "--from",
            "2026-08-31",
            "--to",
            to,
            "--capacity",
            "1024",
            "--codec",
            "zstd1",
            "--orientation",
            "second",
            "--limit-mib",
            "64",
        ],
        &[],
    );
    (
        output.status.code(),
        serde_json::from_slice(&output.stdout).unwrap_or(Value::Null),
        String::from_utf8_lossy(&output.stderr).into_owned(),
    )
}

#[test]
fn days_are_transcoded_published_and_read_with_every_measure_reported() {
    let root = tempfile::tempdir().unwrap();
    let (archive, registry) = copied(root.path());
    let cache = root.path().join("cache");
    fs::create_dir(&cache).unwrap();
    let (code, report, stderr) = check(&archive, &registry, &cache, "2026-10-29");
    assert_eq!(code, Some(0), "{stderr}");
    assert_eq!(report["capacity"], 1024);
    assert_eq!(report["codec"], "zstd1");
    assert_eq!(report["orientation"], "second");
    let days = report["days"].as_array().unwrap();
    assert_eq!(days.len(), 2);
    let sources: Vec<&str> = days[1]["sources"]
        .as_array()
        .unwrap()
        .iter()
        .map(|source| source["source"].as_str().unwrap())
        .collect();
    assert_eq!(sources, ["INDICES/NIFTY", "INDICES_FnO", "STOCKS"]);
    assert_eq!(days[1]["sources"][2]["files"], 44);
    assert!(days[1]["sources"][2]["bytes"].as_u64().unwrap() > 0);
    let reads = &report["reads"];
    assert_eq!(reads["date"], "2026-08-31");
    for measure in [
        "seek_mean_ms",
        "seek_max_ms",
        "one_security_day_ms",
        "stored_open_ms",
        "stored_walk_ms",
        "archive_open_ms",
        "crossing_ms",
        "crossing_replayed_ms",
    ] {
        assert!(reads[measure].as_f64().unwrap() >= 0.0, "{measure}");
    }
    assert!(reads["peak_rss_kib"].as_u64().is_some());
    assert!(cache.join("v1/manifest.json").exists());
}

#[test]
fn a_stored_day_is_not_built_twice_and_a_range_with_no_days_reports_none() {
    let root = tempfile::tempdir().unwrap();
    let (archive, registry) = copied(root.path());
    let cache = root.path().join("cache");
    fs::create_dir(&cache).unwrap();
    let (code, _, stderr) = check(&archive, &registry, &cache, "2026-08-31");
    assert_eq!(code, Some(0), "{stderr}");
    let (code, report, stderr) = check(&archive, &registry, &cache, "2026-08-31");
    assert_eq!(code, Some(1), "the same day was built twice: {report}");
    assert!(stderr.contains("check store"), "{stderr}");
}
