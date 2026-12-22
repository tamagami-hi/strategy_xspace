use super::*;
use crate::archive::chain::columns::{PriceField, QuantityField, Side};
use crate::archive::layout::MatrixKind;
use crate::archive::matrix::columns::Leg;
use crate::archive::source::opens::take;
use crate::archive::support::fixtures;
use crate::backtest::input::DAY_BUDGET_BYTES;
use crate::clock::Clock;
use crate::clock::sources::ChainSource;
use crate::store::codec::Codec;
use crate::store::column::Encoding;
use crate::store::layout::Orientation;
use crate::store::manifest::tests::LIMIT;
use crate::store::publication::{Build, Expected};
use crate::store::transcode::Job;
use crate::store::transcode_day::transcode_day;
use std::fs;
use time::macros::date;

const BIG: usize = 64 * 1024 * 1024;
const DATE: Date = date!(2026 - 10 - 29);
const COLUMNS: [Column; 2] = [
    Column::Price(PriceField::Ltp),
    Column::Quantity(QuantityField::Oi),
];

fn nifty() -> Underlying {
    Underlying::from_name("NIFTY").unwrap()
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

fn built(cache: &Path, archive: &Path) {
    let build = Build::begin(cache, archive, DATE, "source", LIMIT).unwrap();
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
        &crate::scan::support::scan_index(archive),
        1_793_245_600_000,
        Expected::Absent,
    )
    .unwrap();
}

fn access(cache: &Path) -> StoreAccess {
    StoreAccess {
        cache: cache.to_path_buf(),
        limit: BIG,
        allow_untrusted: false,
    }
}

fn sources(archive: &Path) -> Sources {
    Sources {
        archive: archive.to_path_buf(),
        chain: Some(ChainSource {
            underlying: nifty(),
            columns: COLUMNS.to_vec(),
        }),
        matrices: vec![MatrixSource {
            kind: MatrixKind::IndexFno,
            symbols: vec!["NIFTY".to_string()],
            columns: COLUMNS.to_vec(),
        }],
        day_budget_bytes: 1 << 30,
    }
}

fn day_source(archive: &Path) -> DaySource {
    DaySource {
        archive: archive.to_path_buf(),
        underlying: nifty(),
        columns: COLUMNS.to_vec(),
        day_budget_bytes: 1 << 30,
    }
}

fn assert_same(left: &SourceDays, right: &SourceDays) {
    let (a, b) = (left.chain().unwrap(), right.chain().unwrap());
    assert_eq!(a.len(), b.len());
    for frame in 0..a.len() {
        assert_eq!(a.spot(frame), b.spot(frame));
        for position in 0..a.width(frame) {
            assert_eq!(
                a.price(frame, Side::Put, PriceField::Ltp, position),
                b.price(frame, Side::Put, PriceField::Ltp, position)
            );
        }
    }
    let (a, b) = (&left.matrices()[0], &right.matrices()[0]);
    assert_eq!(a.len(), b.len());
    for frame in 0..a.len() {
        for leg in Leg::ALL {
            assert_eq!(
                a.price(frame, 0, leg, PriceField::Ltp),
                b.price(frame, 0, leg, PriceField::Ltp)
            );
        }
    }
}

#[test]
fn a_stored_day_is_read_from_the_store_and_equals_the_archive() {
    let (archive, cache) = (archive_of_the_day(), tempfile::tempdir().unwrap());
    built(cache.path(), archive.path());
    let store = access(cache.path());
    let stored = store.open("INDICES/NIFTY", DATE, archive.path());
    let plan = ChainPlan::new(
        stored.as_ref(),
        archive.path(),
        nifty(),
        DATE,
        &COLUMNS,
        DAY_BUDGET_BYTES,
    )
    .unwrap();
    assert!(matches!(plan, ChainPlan::Stored(_)));
    let wrapped = StoredSources {
        sources: sources(archive.path()),
        store,
    };
    assert_same(
        &wrapped.open(DATE).unwrap(),
        &sources(archive.path()).open(DATE).unwrap(),
    );
}

#[test]
fn a_day_not_stored_or_a_missing_store_reads_the_archive() {
    let (archive, cache) = (archive_of_the_day(), tempfile::tempdir().unwrap());
    let empty = StoredSources {
        sources: sources(archive.path()),
        store: access(cache.path()),
    };
    assert!(
        empty
            .store
            .open("INDICES/NIFTY", DATE, archive.path())
            .is_none()
    );
    assert_same(
        &empty.open(DATE).unwrap(),
        &sources(archive.path()).open(DATE).unwrap(),
    );
    let missing = StoredSources {
        sources: sources(archive.path()),
        store: access(&cache.path().join("nothing-here")),
    };
    assert!(missing.open(DATE).is_ok());
}

#[test]
fn a_changed_source_or_a_refused_block_falls_back_and_the_values_stay_the_archives() {
    let (archive, cache) = (archive_of_the_day(), tempfile::tempdir().unwrap());
    built(cache.path(), archive.path());
    let store = access(cache.path());
    let generation = store
        .open("INDICES/NIFTY", DATE, archive.path())
        .unwrap()
        .generation()
        .to_string();
    let path = cache
        .path()
        .join("v2/2026-10-29")
        .join(generation)
        .join("index/NIFTY/ltp.col");
    let mut bytes = fs::read(&path).unwrap();
    bytes[50] ^= 1;
    fs::write(&path, &bytes).unwrap();
    let wrapped = StoredSources {
        sources: sources(archive.path()),
        store: store.clone(),
    };
    assert_same(
        &wrapped.open(DATE).unwrap(),
        &sources(archive.path()).open(DATE).unwrap(),
    );
    let segment = archive.path().join("INDICES/NIFTY/2026-10-29.bin.zst");
    let unchanged = fs::read(&segment).unwrap();
    fs::write(&segment, unchanged).unwrap();
    assert!(store.open("INDICES/NIFTY", DATE, archive.path()).is_none());
    assert!(wrapped.open(DATE).is_ok());
}

#[test]
fn an_untrusted_day_not_named_reads_the_archive_with_its_flag() {
    let archive = tempfile::tempdir().unwrap();
    let relative = "INDICES/NIFTY/2026-08-27.bin.zst";
    let path = archive.path().join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::copy(fixtures().join("archive").join(relative), path).unwrap();
    let cache = tempfile::tempdir().unwrap();
    let date = date!(2026 - 08 - 27);
    let build = Build::begin(cache.path(), archive.path(), date, "flag", LIMIT).unwrap();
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
    let result = crate::store::transcode::transcode_chain(&job, nifty());
    let (source, manifest) = result.unwrap();
    let sources = std::collections::BTreeMap::from([(source, manifest)]);
    let day = crate::store::manifest::DayManifest::new(date, 1, sources).unwrap();
    build.publish(&day, Expected::Absent).unwrap();
    let mut store = access(cache.path());
    assert!(store.open("INDICES/NIFTY", date, archive.path()).is_none());
    let unnamed = StoredDaySource {
        source: day_source(archive.path()),
        store: store.clone(),
    };
    assert!(unnamed.open(date).unwrap().axis_untrusted());
    store.allow_untrusted = true;
    assert!(store.open("INDICES/NIFTY", date, archive.path()).is_some());
    let named = StoredDaySource {
        source: day_source(archive.path()),
        store,
    };
    assert!(named.open(date).unwrap().axis_untrusted());
}

#[test]
fn the_day_budget_covers_every_plan_whichever_side_it_comes_from() {
    let (archive, cache) = (archive_of_the_day(), tempfile::tempdir().unwrap());
    built(cache.path(), archive.path());
    let mut wrapped = StoredSources {
        sources: sources(archive.path()),
        store: access(cache.path()),
    };
    wrapped.sources.day_budget_bytes = 1;
    assert!(matches!(
        wrapped.open(DATE),
        Err(ClockError::OverBudget { budget: 1, .. })
    ));
    let single = StoredDaySource {
        source: DaySource {
            day_budget_bytes: 1,
            ..day_source(archive.path())
        },
        store: access(cache.path()),
    };
    assert!(matches!(
        single.open(DATE),
        Err(ClockError::OverBudget { budget: 1, .. })
    ));
}

#[test]
fn a_clock_over_the_stored_source_walks_its_days() {
    let (archive, cache) = (archive_of_the_day(), tempfile::tempdir().unwrap());
    built(cache.path(), archive.path());
    let source = StoredDaySource {
        source: day_source(archive.path()),
        store: access(cache.path()),
    };
    let mut clock = Clock::new(source, [DATE]);
    let (date, opened) = clock.next_day().unwrap();
    assert_eq!(date, DATE);
    assert!(!opened.unwrap().is_empty());
    assert!(clock.next_day().is_none());
}

fn refused_after_built(folder: &str) -> (tempfile::TempDir, tempfile::TempDir, StoredSources) {
    let (archive, cache) = (archive_of_the_day(), tempfile::tempdir().unwrap());
    built(cache.path(), archive.path());
    let store = access(cache.path());
    let generation = store
        .open("INDICES/NIFTY", DATE, archive.path())
        .unwrap()
        .generation()
        .to_string();
    let path = cache
        .path()
        .join("v2/2026-10-29")
        .join(generation)
        .join(folder)
        .join("ltp.col");
    let mut bytes = fs::read(&path).unwrap();
    bytes[50] ^= 1;
    fs::write(&path, &bytes).unwrap();
    let wrapped = StoredSources {
        sources: sources(archive.path()),
        store,
    };
    (archive, cache, wrapped)
}

fn decodes_of(root: &Path) -> Vec<(String, u32)> {
    take(root)
        .into_iter()
        .map(|(path, count)| (path.display().to_string(), count.decodes()))
        .filter(|(_, decodes)| *decodes > 0)
        .collect()
}

#[test]
fn a_stored_matrix_that_fails_reads_the_archive_in_one_pass() {
    let (archive, _cache, wrapped) = refused_after_built("index_fno");
    take(archive.path());
    let read = wrapped.open(DATE).unwrap();
    assert!(!read.is_from_store());
    let decoded = decodes_of(archive.path());
    take(archive.path());
    assert_same(&read, &sources(archive.path()).open(DATE).unwrap());
    assert_eq!(decoded, [("INDICES_FnO/2026-10-29.bin.zst".to_string(), 1)]);
}

#[test]
fn a_stored_chain_that_fails_reads_the_archive_in_one_pass() {
    let (archive, _cache, wrapped) = refused_after_built("index/NIFTY");
    take(archive.path());
    let read = wrapped.open(DATE).unwrap();
    assert!(!read.is_from_store());
    let decoded = decodes_of(archive.path());
    take(archive.path());
    assert_same(&read, &sources(archive.path()).open(DATE).unwrap());
    assert_eq!(
        decoded,
        [("INDICES/NIFTY/2026-10-29.bin.zst".to_string(), 1)]
    );
}
