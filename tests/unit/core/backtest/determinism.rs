#[path = "golden_seconds.rs"]
mod golden_seconds;
use crate::archive::support::fixtures;
use crate::backtest::support::{Bench, fields, opening_second};
use crate::registry::log::read_log;
use crate::results::daily::{DAILY_FILE, DailyRow, DataSource};
use crate::results::table::read_table;
use crate::store::codec::Codec;
use crate::store::column::Encoding;
use crate::store::day_source::StoreAccess;
use crate::store::layout::Orientation;
use crate::store::manifest::tests::LIMIT;
use crate::store::publication::{Build, Expected};
use crate::store::transcode::Job;
use crate::store::transcode_day::transcode_day;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use time::Date;
use time::macros::date;

const DAY: Date = date!(2026 - 10 - 29);
const BIG: usize = 64 * 1024 * 1024;

fn files_under(root: &Path, at: &Path, found: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(at).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files_under(root, &path, found);
        } else {
            let name = path.strip_prefix(root).unwrap().to_path_buf();
            found.insert(name, fs::read(&path).unwrap());
        }
    }
}

fn written(bench: &Bench) -> (tempfile::TempDir, BTreeMap<PathBuf, Vec<u8>>) {
    let (folder, summary) = bench.run(&opening_second("NIFTY"), fields(DAY, DAY));
    summary.unwrap();
    let mut found = BTreeMap::new();
    files_under(folder.path(), folder.path(), &mut found);
    (folder, found)
}

fn archive_of_the_day() -> tempfile::TempDir {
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
    archive
}

fn stored_day(cache: &Path, archive: &Path) {
    let build = Build::begin(cache, archive, DAY, "source", LIMIT).unwrap();
    let registry = read_log(&fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap());
    let job = Job {
        build: &build,
        encoding: Encoding {
            capacity: 1024,
            orientation: Orientation::SecurityMajor,
            codec: Codec::Lz4,
        },
        limit: BIG,
        stop: &|| false,
    };
    transcode_day(
        &job,
        &registry.registry,
        1_793_245_600_000,
        Expected::Absent,
    )
    .unwrap();
}

#[test]
fn the_same_inputs_write_the_same_bytes() {
    let bench = Bench::archive();
    let (_first_folder, first) = written(&bench);
    let (_second_folder, second) = written(&bench);
    assert!(first.len() > 5, "{:?}", first.keys());
    assert_eq!(first, second);
}

#[test]
fn a_store_backed_day_writes_the_bytes_of_an_archive_backed_day_but_its_source() {
    let (archive, cache) = (archive_of_the_day(), tempfile::tempdir().unwrap());
    stored_day(cache.path(), archive.path());
    let mut bench = Bench::archive();
    bench.archive = archive.path().to_path_buf();
    bench.registry =
        read_log(&fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap()).registry;
    let (plain_folder, mut plain) = written(&bench);
    bench.store = Some(StoreAccess {
        cache: cache.path().to_path_buf(),
        limit: BIG,
        allow_untrusted: false,
    });
    let (stored_folder, mut stored) = written(&bench);
    let daily = |folder: &Path| -> Vec<DailyRow> { read_table(&folder.join(DAILY_FILE)).unwrap() };
    let plain_days = daily(plain_folder.path());
    let stored_days = daily(stored_folder.path());
    assert_eq!(plain_days[0].data_source, Some(DataSource::Archive));
    assert_eq!(stored_days[0].data_source, Some(DataSource::Store));
    let same = |day: &DailyRow| DailyRow {
        data_source: None,
        ..day.clone()
    };
    assert_eq!(same(&plain_days[0]), same(&stored_days[0]));
    let views = |files: &mut BTreeMap<PathBuf, Vec<u8>>| {
        files.retain(|path, _| !path.ends_with(DAILY_FILE));
    };
    views(&mut plain);
    views(&mut stored);
    assert_eq!(plain, stored);
}
