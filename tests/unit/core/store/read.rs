use super::*;
use crate::archive::chain::columns::{PriceField, QuantityField, Side, WIRE_ORDER};
use crate::archive::chain::day::DayColumns;
use crate::archive::chain::plan::{files_of_day, plan_day};
use crate::archive::layout::Underlying;
use crate::archive::matrix::plan::{matrix_files_of_day, plan_matrix_day};
use crate::archive::support::fixtures;
use crate::registry::log::read_log;
use crate::store::codec::Codec;
use crate::store::column::Encoding;
use crate::store::layout::Orientation;
use crate::store::manifest::tests::LIMIT;
use crate::store::publication::{Build, Catalog, Expected};
use crate::store::transcode::Job;
use crate::store::transcode_day::transcode_day;
use std::fs;
use std::path::Path;
use time::macros::date;

const BIG: usize = 64 * 1024 * 1024;

fn nifty() -> Underlying {
    Underlying::from_name("NIFTY").unwrap()
}

fn copied(files: &[(&str, &str)]) -> tempfile::TempDir {
    let archive = tempfile::tempdir().unwrap();
    for (root, relative) in files {
        let path = archive.path().join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::copy(fixtures().join(root).join(relative), path).unwrap();
    }
    archive
}

fn built(cache: &Path, archive: &Path, date: Date, orientation: Orientation) {
    let build = Build::begin(cache, archive, date, "read", LIMIT).unwrap();
    let registry = read_log(&fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap());
    let job = Job {
        build: &build,
        encoding: Encoding {
            capacity: 1024,
            orientation,
            codec: Codec::ZstdLevel1,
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

fn stored(cache: &Path, archive: &Path, date: Date, source: &str, untrusted: bool) -> StoredSource {
    let catalog = Catalog::open(cache, LIMIT).unwrap();
    let place = catalog
        .locate(date, source, archive, untrusted)
        .unwrap()
        .unwrap();
    StoredSource::open(place, source, date, BIG).unwrap()
}

pub(crate) fn assert_same_chain(store: &DayColumns, archive: &DayColumns, columns: &[Column]) {
    assert_eq!(store.date(), archive.date());
    assert_eq!(store.expiry_date(), archive.expiry_date());
    assert_eq!(store.axis_untrusted(), archive.axis_untrusted());
    assert_eq!(store.duplicates(), archive.duplicates());
    assert_eq!(store.refused_frames(), archive.refused_frames());
    assert_eq!(store.len(), archive.len());
    assert_eq!(store.heap_bytes(), archive.heap_bytes());
    for frame in 0..archive.len() {
        assert_eq!(store.timestamp_ms(frame), archive.timestamp_ms(frame));
        assert_eq!(store.spot(frame), archive.spot(frame));
        assert_eq!(store.vix(frame), archive.vix(frame));
        assert_eq!(store.strikes(frame), archive.strikes(frame));
        for position in 0..archive.width(frame) {
            for side in [Side::Call, Side::Put] {
                for column in columns {
                    match *column {
                        Column::Price(field) => assert_eq!(
                            store.price(frame, side, field, position),
                            archive.price(frame, side, field, position),
                        ),
                        Column::Quantity(field) => assert_eq!(
                            store.quantity(frame, side, field, position),
                            archive.quantity(frame, side, field, position),
                        ),
                    }
                }
            }
        }
    }
}

#[test]
fn a_stored_chain_day_answers_every_accessor_as_the_archive_does() {
    for orientation in [Orientation::SecurityMajor, Orientation::SecondMajor] {
        for (date, name) in [
            (date!(2026 - 10 - 29), "2026-10-29"),
            (date!(2026 - 09 - 01), "2026-09-01"),
            (date!(2026 - 08 - 31), "2026-08-31"),
            (date!(2026 - 08 - 27), "2026-08-27"),
        ] {
            let archive = fixtures().join("archive");
            let (cache, only) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
            let folder = only.path().join("INDICES/NIFTY");
            fs::create_dir_all(&folder).unwrap();
            for entry in fs::read_dir(archive.join("INDICES/NIFTY")).unwrap() {
                let entry = entry.unwrap();
                if entry.file_name().to_string_lossy().starts_with(name) {
                    fs::copy(entry.path(), folder.join(entry.file_name())).unwrap();
                }
            }
            built(cache.path(), only.path(), date, orientation);
            let source = stored(cache.path(), only.path(), date, "INDICES/NIFTY", true);
            let plan = source.plan_chain(&WIRE_ORDER).unwrap();
            let files = files_of_day(only.path(), nifty(), date).unwrap();
            let from_archive = plan_day(files, &WIRE_ORDER).unwrap();
            assert_eq!(plan.heap_bytes(), from_archive.heap_bytes());
            let day = plan.build().unwrap();
            assert_same_chain(&day, &from_archive.build().unwrap(), &WIRE_ORDER);
        }
    }
}

#[test]
fn a_subset_of_columns_holds_only_those_and_a_repeat_is_counted_once() {
    let archive = copied(&[("archive", "INDICES/NIFTY/2026-10-29.bin.zst")]);
    let (cache, date) = (tempfile::tempdir().unwrap(), date!(2026 - 10 - 29));
    built(
        cache.path(),
        archive.path(),
        date,
        Orientation::SecurityMajor,
    );
    let source = stored(cache.path(), archive.path(), date, "INDICES/NIFTY", false);
    let asked = [
        Column::Price(PriceField::Bid),
        Column::Quantity(QuantityField::Oi),
        Column::Price(PriceField::Bid),
    ];
    let day = source.plan_chain(&asked).unwrap().build().unwrap();
    let files = files_of_day(archive.path(), nifty(), date).unwrap();
    let from_archive = plan_day(files, &asked).unwrap().build().unwrap();
    assert!(day.holds(asked[0]) && day.holds(asked[1]));
    assert!(!day.holds(Column::Price(PriceField::Ltp)));
    assert_same_chain(&day, &from_archive, &asked);
}

#[test]
fn a_stored_matrix_day_answers_every_accessor_as_the_archive_does() {
    matrix_reads_as_the_archive(Orientation::SecurityMajor);
    matrix_reads_as_the_archive(Orientation::SecondMajor);
}

fn matrix_reads_as_the_archive(orientation: Orientation) {
    let archive = copied(&[
        ("archive", "INDICES/NIFTY/2026-10-29.bin.zst"),
        ("matrix", "INDICES_FnO/2026-10-29.bin.zst"),
        ("matrix", "STOCKS/2026-10-29.bin.zst"),
        ("matrix", "STOCKS/2026-10-29.p2.bin.zst"),
    ]);
    let (cache, date) = (tempfile::tempdir().unwrap(), date!(2026 - 10 - 29));
    built(cache.path(), archive.path(), date, orientation);
    for kind in [MatrixKind::Stocks, MatrixKind::IndexFno] {
        let source = stored(cache.path(), archive.path(), date, kind.folder(), false);
        let mut symbols: Vec<String> = source
            .grid()
            .axes
            .iter()
            .flat_map(|axis| axis.rows().unwrap().iter().map(|row| row.symbol.clone()))
            .collect();
        symbols.sort();
        symbols.dedup();
        symbols.push("NOT-LISTED".to_string());
        let plan = source.plan_matrix(&symbols, &WIRE_ORDER).unwrap();
        let files = matrix_files_of_day(archive.path(), kind, date).unwrap();
        let from_archive = plan_matrix_day(files, &symbols, &WIRE_ORDER).unwrap();
        let (day, expected) = (plan.build().unwrap(), from_archive.build().unwrap());
        assert_eq!(day.kind(), expected.kind());
        assert_eq!(day.len(), expected.len());
        assert_eq!(day.duplicates(), expected.duplicates());
        assert_eq!(day.refused_frames(), expected.refused_frames());
        for frame in 0..expected.len() {
            assert_eq!(day.timestamp_ms(frame), expected.timestamp_ms(frame));
            for (row, symbol) in symbols.iter().enumerate() {
                for leg in Leg::ALL {
                    assert_eq!(
                        day.has_leg(frame, row, leg),
                        expected.has_leg(frame, row, leg)
                    );
                    assert_eq!(
                        day.expiry(frame, row, leg),
                        expected.expiry(frame, row, leg)
                    );
                    for column in WIRE_ORDER {
                        match column {
                            Column::Price(field) => assert_eq!(
                                day.price(frame, row, leg, field),
                                expected.price(frame, row, leg, field),
                                "{symbol} {} {leg:?}",
                                column.name()
                            ),
                            Column::Quantity(field) => assert_eq!(
                                day.quantity(frame, row, leg, field),
                                expected.quantity(frame, row, leg, field),
                                "{symbol} {} {leg:?}",
                                column.name()
                            ),
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn locate_needs_an_opt_in_for_untrusted_days_and_refuses_a_changed_source_set() {
    let archive = copied(&[("archive", "INDICES/NIFTY/2026-08-27.bin.zst")]);
    let (cache, date) = (tempfile::tempdir().unwrap(), date!(2026 - 08 - 27));
    built(
        cache.path(),
        archive.path(),
        date,
        Orientation::SecurityMajor,
    );
    let catalog = Catalog::open(cache.path(), LIMIT).unwrap();
    assert_eq!(
        catalog
            .locate(date, "INDICES/NIFTY", archive.path(), false)
            .unwrap_err()
            .kind(),
        "untrusted"
    );
    assert!(
        catalog
            .locate(date, "INDICES/NIFTY", archive.path(), true)
            .unwrap()
            .is_some()
    );
    let path = archive.path().join("INDICES/NIFTY/2026-08-27.bin.zst");
    fs::copy(
        &path,
        archive.path().join("INDICES/NIFTY/2026-08-27.p2.bin.zst"),
    )
    .unwrap();
    assert_eq!(
        catalog
            .locate(date, "INDICES/NIFTY", archive.path(), true)
            .unwrap_err()
            .kind(),
        "changed"
    );
}

#[test]
fn locate_refuses_a_segment_of_another_size_or_time_and_a_short_artifact() {
    let archive = copied(&[("archive", "INDICES/NIFTY/2026-10-29.bin.zst")]);
    let (cache, date) = (tempfile::tempdir().unwrap(), date!(2026 - 10 - 29));
    built(
        cache.path(),
        archive.path(),
        date,
        Orientation::SecurityMajor,
    );
    let catalog = Catalog::open(cache.path(), LIMIT).unwrap();
    let place = catalog
        .locate(date, "INDICES/NIFTY", archive.path(), false)
        .unwrap()
        .unwrap();
    let column = place.file("ltp.col").unwrap();
    let whole = fs::read(&column).unwrap();
    fs::write(&column, &whole[..whole.len() - 1]).unwrap();
    assert_eq!(
        catalog
            .locate(date, "INDICES/NIFTY", archive.path(), false)
            .unwrap_err()
            .kind(),
        "invalid"
    );
    fs::write(&column, &whole).unwrap();
    assert!(
        catalog
            .locate(date, "INDICES/NIFTY", archive.path(), false)
            .is_ok()
    );
    let segment = archive.path().join("INDICES/NIFTY/2026-10-29.bin.zst");
    let bytes = fs::read(&segment).unwrap();
    fs::write(&segment, bytes).unwrap();
    assert_eq!(
        catalog
            .locate(date, "INDICES/NIFTY", archive.path(), false)
            .unwrap_err()
            .kind(),
        "changed"
    );
}

#[test]
fn a_damaged_block_or_grid_is_refused_when_read_and_never_repaired() {
    let archive = copied(&[("archive", "INDICES/NIFTY/2026-10-29.bin.zst")]);
    let (cache, date) = (tempfile::tempdir().unwrap(), date!(2026 - 10 - 29));
    built(
        cache.path(),
        archive.path(),
        date,
        Orientation::SecurityMajor,
    );
    let source = stored(cache.path(), archive.path(), date, "INDICES/NIFTY", false);
    let path = source.place.file("bid.col").unwrap();
    let mut bytes = fs::read(&path).unwrap();
    bytes[50] ^= 1;
    fs::write(&path, &bytes).unwrap();
    let asked = [Column::Price(PriceField::Bid)];
    assert!(source.plan_chain(&asked).unwrap().build().is_err());
    let catalog = Catalog::open(cache.path(), LIMIT).unwrap();
    let place = catalog
        .locate(date, "INDICES/NIFTY", archive.path(), false)
        .unwrap()
        .unwrap();
    let grid = place.file("grid.bin").unwrap();
    let mut bytes = fs::read(&grid).unwrap();
    let at = bytes.len() - 1;
    bytes[at] ^= 1;
    fs::write(&grid, &bytes).unwrap();
    assert_eq!(
        StoredSource::open(place, "INDICES/NIFTY", date, BIG)
            .unwrap_err()
            .kind(),
        "grid"
    );
}

#[test]
fn a_listed_quantity_that_reads_unknown_is_refused_and_a_foreign_source_too() {
    let archive = copied(&[
        ("archive", "INDICES/NIFTY/2026-10-29.bin.zst"),
        ("matrix", "INDICES_FnO/2026-10-29.bin.zst"),
    ]);
    let (cache, date) = (tempfile::tempdir().unwrap(), date!(2026 - 10 - 29));
    built(
        cache.path(),
        archive.path(),
        date,
        Orientation::SecurityMajor,
    );
    let source = stored(cache.path(), archive.path(), date, "INDICES/NIFTY", false);
    assert_eq!(
        known(None, Column::Quantity(QuantityField::Oi))
            .unwrap_err()
            .kind(),
        "quantity"
    );
    assert_eq!(
        source.plan_matrix(&[], &WIRE_ORDER).err().unwrap().kind(),
        "source"
    );
    let matrix = stored(cache.path(), archive.path(), date, "INDICES_FnO", false);
    assert_eq!(
        matrix.plan_chain(&WIRE_ORDER).err().unwrap().kind(),
        "source"
    );
    assert_eq!(source.column("nothing").unwrap_err().kind(), "manifest");
    assert!(!source.generation().is_empty());
}

#[test]
fn a_block_is_found_by_its_second_without_reading_another() {
    let archive = copied(&[("archive", "INDICES/NIFTY/2026-10-29.bin.zst")]);
    let (cache, date) = (tempfile::tempdir().unwrap(), date!(2026 - 10 - 29));
    built(
        cache.path(),
        archive.path(),
        date,
        Orientation::SecurityMajor,
    );
    let source = stored(cache.path(), archive.path(), date, "INDICES/NIFTY", false);
    let column = source.column("ltp").unwrap();
    let (first, last) = source.grid().bounds().unwrap();
    assert_eq!(column.place(first), Some((0, 0)));
    assert_eq!(column.place(last), Some((0, last - first)));
    assert_eq!(column.place(first - 1), None);
    assert_eq!(column.place(last + 1), None);
}

#[path = "read_lots.rs"]
mod lots;
