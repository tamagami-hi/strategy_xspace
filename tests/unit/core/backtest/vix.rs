use super::*;
use crate::archive::support::fixtures;
use crate::clock::Opens;
use crate::registry::log::read_log;
use crate::store::codec::Codec;
use crate::store::column::Encoding;
use crate::store::layout::Orientation;
use crate::store::manifest::tests::LIMIT;
use crate::store::publication::{Build, Expected};
use crate::store::transcode::Job;
use crate::store::transcode_day::transcode_day;
use std::fs;
use time::macros::date;

const DAY: Date = date!(2026 - 10 - 29);
const BIG: usize = 64 * 1024 * 1024;
const NIFTY_DAY: &str = "INDICES/NIFTY/2026-10-29.bin.zst";

fn archive_of_the_day() -> tempfile::TempDir {
    let archive = tempfile::tempdir().unwrap();
    for (from, relative) in [
        (fixtures().join("archive").join(NIFTY_DAY), NIFTY_DAY),
        (
            fixtures().join("sensex/INDICES/SENSEX/2026-10-29.bin.zst"),
            "INDICES/SENSEX/2026-10-29.bin.zst",
        ),
    ] {
        let path = archive.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::copy(from, path).unwrap();
    }
    archive
}

fn stored(archive: &Path) -> tempfile::TempDir {
    let cache = tempfile::tempdir().unwrap();
    let build = Build::begin(cache.path(), archive, DAY, "vix", LIMIT).unwrap();
    let log = fs::read(fixtures().join("registry/registry.v1.sensex.log")).unwrap();
    let job = Job {
        build: &build,
        encoding: Encoding {
            capacity: 1024,
            orientation: Orientation::SecurityMajor,
            codec: Codec::ZstdLevel1,
        },
        limit: BIG,
        stop: &|| false,
    };
    transcode_day(
        &job,
        &read_log(&log).registry,
        1_793_245_600_000,
        Expected::Absent,
    )
    .unwrap();
    cache
}

fn unreadable_with_its_size_and_time(path: &Path) {
    let modified = fs::metadata(path).unwrap().modified().unwrap();
    let mut bytes = fs::read(path).unwrap();
    let middle = bytes.len() / 2;
    for byte in &mut bytes[middle - 64..middle + 64] {
        *byte ^= 0x5a;
    }
    fs::write(path, &bytes).unwrap();
    let file = fs::File::options().write(true).open(path).unwrap();
    file.set_modified(modified).unwrap();
}

fn first_vix(source: &mut VixSource) -> Option<i64> {
    let stop = AtomicBool::new(false);
    match source.next_sources(None, &stop) {
        Ok(VixDay::Chain(day)) => day.vix(0),
        _ => None,
    }
}

#[test]
fn another_underlyings_vix_is_read_from_the_store_when_it_holds_the_day() {
    let archive = archive_of_the_day();
    let cache = stored(archive.path());
    let store = StoreAccess {
        cache: cache.path().to_path_buf(),
        limit: BIG,
        allow_untrusted: false,
    };
    let nifty = DaySource {
        archive: archive.path().to_path_buf(),
        underlying: Underlying::from_name("NIFTY").unwrap(),
        columns: Vec::new(),
        day_budget_bytes: DAY_BUDGET_BYTES,
    };
    let expected = nifty.open(DAY).unwrap().vix(0);
    assert!(expected.is_some());
    unreadable_with_its_size_and_time(&archive.path().join(NIFTY_DAY));
    assert!(nifty.open(DAY).is_err());
    let from_archive = VixSource::new(archive.path(), None, "SENSEX", None, &[DAY], true);
    let from_store = VixSource::new(archive.path(), Some(&store), "SENSEX", None, &[DAY], true);
    assert_eq!(first_vix(&mut { from_archive }), None);
    assert_eq!(first_vix(&mut { from_store }), expected);
}
