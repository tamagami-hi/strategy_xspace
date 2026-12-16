use crate::archive::support::fixtures;
use crate::registry::log::read_log;
use crate::store::codec::Codec;
use crate::store::column::Encoding;
use crate::store::layout::Orientation;
use crate::store::manifest::tests::LIMIT;
use crate::store::publication::{Build, Expected};
use crate::store::transcode::Job;
use crate::store::transcode_day::transcode_day;
use serde::Deserialize;
use serde_json::Value;
use std::fs;
use std::path::{Path, PathBuf};
use time::macros::date;

const V1_ARTIFACTS: [&str; 3] = ["grid.bin", "ts_ms.col", "securities.bin"];
const V1_GRID_MAGIC: &[u8; 8] = b"SSPGRID\0";

#[derive(Deserialize)]
struct V1Source {
    #[serde(rename = "ids")]
    _ids: Vec<u32>,
}

fn v1_schema(day: &Value) -> Result<(), String> {
    match day["ssp_schema"].as_u64() {
        Some(1) => Ok(()),
        other => Err(format!("unsupported manifest schema {other:?}")),
    }
}

fn v1_ids(source: &Value) -> Result<(), String> {
    V1Source::deserialize(source)
        .map(|_| ())
        .map_err(|error| error.to_string())
}

fn v1_artifacts(source: &Value) -> Result<(), String> {
    match V1_ARTIFACTS
        .iter()
        .find(|name| source["files"].get(**name).is_none())
    {
        None => Ok(()),
        Some(name) => Err(format!("{name} is missing")),
    }
}

fn v1_grid(bytes: &[u8]) -> Result<(), String> {
    if bytes.len() >= 10 && &bytes[..8] == V1_GRID_MAGIC && bytes[8..10] == 1u16.to_le_bytes() {
        Ok(())
    } else {
        Err("header".to_string())
    }
}

fn files_named(at: &Path, name: &str, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(at).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_named(&path, name, found);
        } else if path.file_name().is_some_and(|file| file == name) {
            found.push(path);
        }
    }
}

fn named(at: &Path, name: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    files_named(at, name, &mut found);
    found
}

#[test]
fn the_previous_release_refuses_a_v2_day_four_ways() {
    let (archive, cache) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let relative = "INDICES/NIFTY/2026-10-29.bin.zst";
    let path = archive.path().join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::copy(fixtures().join("archive").join(relative), path).unwrap();
    let build = Build::begin(
        cache.path(),
        archive.path(),
        date!(2026 - 10 - 29),
        "release",
        LIMIT,
    )
    .unwrap();
    let job = Job {
        build: &build,
        encoding: Encoding {
            capacity: 1024,
            orientation: Orientation::SecurityMajor,
            codec: Codec::Lz4,
        },
        limit: 64 * 1024 * 1024,
        stop: &|| false,
    };
    let registry = read_log(&fs::read(fixtures().join("registry/registry.v1.log")).unwrap());
    transcode_day(
        &job,
        &registry.registry,
        1_793_245_600_000,
        Expected::Absent,
    )
    .unwrap();
    assert!(!cache.path().join("v1").exists());
    let days = named(cache.path(), "day.json");
    assert_eq!(days.len(), 1);
    assert!(days[0].starts_with(cache.path().join("v2/2026-10-29")));
    assert!(cache.path().join("v2/manifest.json").is_file());
    let day: Value = serde_json::from_slice(&fs::read(&days[0]).unwrap()).unwrap();
    assert_eq!(
        v1_schema(&day).unwrap_err(),
        "unsupported manifest schema Some(2)"
    );
    let source = &day["sources"]["INDICES/NIFTY"];
    assert!(v1_ids(source).unwrap_err().contains("missing field `ids`"));
    assert_eq!(
        v1_artifacts(source).unwrap_err(),
        "securities.bin is missing"
    );
    let grids = named(cache.path(), "grid.bin");
    assert_eq!(grids.len(), 1);
    assert_eq!(
        v1_grid(&fs::read(&grids[0]).unwrap()).unwrap_err(),
        "header"
    );
    assert!(named(cache.path(), "securities.bin").is_empty());
    assert_eq!(named(cache.path(), "keys.bin").len(), 1);
}
