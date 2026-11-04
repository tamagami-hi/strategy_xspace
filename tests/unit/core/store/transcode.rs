use super::*;
use crate::archive::chain::columns::Side;
use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::archive::support::{decompressed, fixtures};
use crate::registry::log::read_log;
use crate::store::codec::Codec;
use crate::store::column::ColumnFile;
use crate::store::layout::Orientation;
use crate::store::manifest::tests::LIMIT;
use crate::store::manifest::{DayManifest, SourceManifest};
use crate::store::publication::{Catalog, Expected, LocatedSource};
use std::fs;
use std::path::Path;
use time::Date;
use time::macros::date;

const BIG: usize = 64 * 1024 * 1024;
const ENCODINGS: [Encoding; 8] = {
    const fn encoding(capacity: u32, orientation: Orientation, codec: Codec) -> Encoding {
        Encoding {
            capacity,
            orientation,
            codec,
        }
    }
    [
        encoding(1024, Orientation::SecurityMajor, Codec::Lz4),
        encoding(1024, Orientation::SecurityMajor, Codec::ZstdLevel1),
        encoding(1024, Orientation::SecondMajor, Codec::Lz4),
        encoding(1024, Orientation::SecondMajor, Codec::ZstdLevel1),
        encoding(3600, Orientation::SecurityMajor, Codec::Lz4),
        encoding(3600, Orientation::SecurityMajor, Codec::ZstdLevel1),
        encoding(3600, Orientation::SecondMajor, Codec::Lz4),
        encoding(3600, Orientation::SecondMajor, Codec::ZstdLevel1),
    ]
};

fn registry() -> Registry {
    read_log(&fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap()).registry
}

fn nifty() -> Underlying {
    Underlying::from_name("NIFTY").unwrap()
}

pub(crate) fn publish(
    cache: &Path,
    archive: &Path,
    date: Date,
    encoding: Encoding,
    limit: usize,
) -> Result<(String, SourceManifest), TranscodeError> {
    let build = Build::begin(cache, archive, date, "transcode", LIMIT)?;
    let job = Job {
        build: &build,
        encoding,
        limit,
        stop: &|| false,
    };
    let (source, manifest) = transcode_chain(&job, nifty(), &registry())?;
    let sources = BTreeMap::from([(source.clone(), manifest.clone())]);
    let day = DayManifest::new(date, 1_793_245_600_000, sources)?;
    build.publish(&day, Expected::Absent)?;
    Ok((source, manifest))
}

fn located(cache: &Path, archive: &Path, date: Date) -> LocatedSource {
    Catalog::open(cache, LIMIT)
        .unwrap()
        .lookup(date, "INDICES/NIFTY", archive, true)
        .unwrap()
        .unwrap()
}

fn read_grid(place: &LocatedSource, date: Date) -> SourceGrid {
    let file = |name: &str| fs::read(place.file(name).unwrap()).unwrap();
    let (grid, times, securities) = (file("grid.bin"), file("ts_ms.col"), file("securities.bin"));
    SourceGrid::read(
        "INDICES/NIFTY",
        date,
        &place.manifest,
        [&grid, &times, &securities],
        LIMIT,
    )
    .unwrap()
}

struct Stored {
    bytes: Vec<u8>,
}

impl Stored {
    fn open(place: &LocatedSource, field: Column) -> Self {
        Self {
            bytes: fs::read(place.file(&format!("{}.col", field.name())).unwrap()).unwrap(),
        }
    }

    fn block_of(&self, second: u32) -> (Block, u32) {
        let column = ColumnFile::parse(&self.bytes[..]).unwrap();
        let shape = column.shape();
        let index = (second - shape.first) / column.encoding().capacity;
        let row = (second - shape.first) % column.encoding().capacity;
        (column.block(index, BIG).unwrap(), row)
    }
}

fn assert_day_matches(place: &LocatedSource, archive: &Path, date: Date) {
    let grid = read_grid(place, date);
    let day = DayColumns::open(archive, nifty(), date, &WIRE_ORDER).unwrap();
    assert_eq!(day.len(), grid.len());
    assert_eq!(place.manifest.frames, day.len() as u64);
    assert_eq!(place.manifest.duplicates, day.duplicates());
    assert_eq!(place.manifest.refused, day.refused_frames());
    assert_eq!(place.manifest.axis_untrusted, day.axis_untrusted());
    let ltp = Stored::open(place, Column::Price(PriceField::Ltp));
    for field in WIRE_ORDER {
        let stored = Stored::open(place, field);
        for frame in 0..day.len() {
            let capture = &grid.captures[frame];
            assert_eq!(capture.timestamp_ms, day.timestamp_ms(frame));
            let (block, row) = stored.block_of(capture.second);
            let ids = grid.axis(capture.second).unwrap().ids().collect::<Vec<_>>();
            let security = |id: u32| grid.ids().binary_search(&id).unwrap() as u32;
            assert_eq!(
                day.strikes(frame),
                grid.axis(capture.second).unwrap().strikes().unwrap()
            );
            for position in 0..day.width(frame) {
                for (slot, side) in [Side::Call, Side::Put].into_iter().enumerate() {
                    let at = security(ids[2 + 2 * position + slot]);
                    match field {
                        Column::Price(price) => assert_eq!(
                            block.price(at, row).unwrap(),
                            day.price(frame, side, price, position),
                            "{} frame {frame} strike {position}",
                            field.name()
                        ),
                        Column::Quantity(quantity) => assert_eq!(
                            block.quantity(at, row).unwrap(),
                            Some(day.quantity(frame, side, quantity, position)),
                            "{} frame {frame} strike {position}",
                            field.name()
                        ),
                    }
                }
            }
            for (position, sid) in grid.ids().iter().enumerate() {
                if !ids.contains(sid) {
                    let cell = match field {
                        Column::Price(_) => block.price(position as u32, row).unwrap(),
                        Column::Quantity(_) => block
                            .quantity(position as u32, row)
                            .unwrap()
                            .map(|q| q as i64),
                    };
                    assert_eq!(cell, None, "unlisted SID {sid} holds a value");
                }
            }
        }
    }
    for frame in 0..day.len() {
        let capture = &grid.captures[frame];
        let ids = grid.axis(capture.second).unwrap().ids().collect::<Vec<_>>();
        let (block, row) = ltp.block_of(capture.second);
        let security = |id: u32| grid.ids().binary_search(&id).unwrap() as u32;
        assert_eq!(block.price(security(ids[0]), row).unwrap(), day.spot(frame));
        assert_eq!(block.price(security(ids[1]), row).unwrap(), day.vix(frame));
    }
}

fn narrowest(archive: &Path, date: Date, encoding: Encoding) -> usize {
    let axes = scan_day_axes(&files_of_day(archive, nifty(), date).unwrap());
    let grid = SourceGrid::chain(&axes, &registry(), LIMIT).unwrap();
    let shape = Shape::of(&grid).unwrap();
    let raw = shape.layout(encoding, 0, BIG).unwrap().raw_len();
    grid.heap_bytes() + 44 + encoding.codec.bound(raw) + raw
}

#[test]
fn every_cell_of_every_field_equals_the_archive_in_every_encoding() {
    let archive = fixtures().join("archive");
    let date = date!(2026 - 10 - 29);
    for encoding in ENCODINGS {
        let cache = tempfile::tempdir().unwrap();
        publish(cache.path(), &archive, date, encoding, BIG).unwrap();
        let place = located(cache.path(), &archive, date);
        assert_day_matches(&place, &archive, date);
    }
}

#[test]
fn segmented_sliding_and_untrusted_days_keep_the_archives_rule_counts_and_flag() {
    let archive = fixtures().join("archive");
    for date in [
        date!(2026 - 08 - 31),
        date!(2026 - 08 - 27),
        date!(2026 - 09 - 01),
    ] {
        let cache = tempfile::tempdir().unwrap();
        publish(cache.path(), &archive, date, ENCODINGS[0], BIG).unwrap();
        let place = located(cache.path(), &archive, date);
        assert_day_matches(&place, &archive, date);
    }
}

fn respaced_day(root: &Path, order: &[(usize, u64)]) -> Date {
    let date = date!(2026 - 10 - 29);
    let source = fixtures().join("archive/INDICES/NIFTY/2026-10-29.bin.zst");
    let raw = decompressed(&source);
    let mut records = Vec::new();
    let mut at = 0;
    while at < raw.len() {
        let length = u32::from_le_bytes(raw[at..at + 4].try_into().unwrap()) as usize;
        records.push(raw[at..at + 4 + length].to_vec());
        at += 4 + length;
    }
    let mut written = records[0].clone();
    for (frame, offset_ms) in order {
        let mut record = records[1 + frame].clone();
        let stamp = u64::from_le_bytes(record[8..16].try_into().unwrap());
        record[8..16].copy_from_slice(&(stamp + offset_ms).to_le_bytes());
        written.extend(record);
    }
    let folder = root.join("INDICES/NIFTY");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        folder.join("2026-10-29.bin.zst"),
        zstd::encode_all(&written[..], 3).unwrap(),
    )
    .unwrap();
    date
}

#[test]
fn a_day_across_blocks_keeps_each_second_in_its_own_block() {
    let archive = tempfile::tempdir().unwrap();
    let date = respaced_day(archive.path(), &[(0, 0), (1, 1_500_000), (2, 2_400_000)]);
    let cache = tempfile::tempdir().unwrap();
    publish(cache.path(), archive.path(), date, ENCODINGS[0], BIG).unwrap();
    let place = located(cache.path(), archive.path(), date);
    let bytes = fs::read(place.file("ltp.col").unwrap()).unwrap();
    assert_eq!(
        ColumnFile::parse(&bytes[..]).unwrap().shape().blocks(1024),
        3
    );
    assert_day_matches(&place, archive.path(), date);
}

#[test]
fn a_frame_written_behind_a_later_block_reopens_its_segment_and_reads_true() {
    let archive = tempfile::tempdir().unwrap();
    let date = respaced_day(archive.path(), &[(0, 0), (1, 2_400_000), (2, 1_500_000)]);
    let cache = tempfile::tempdir().unwrap();
    publish(cache.path(), archive.path(), date, ENCODINGS[0], BIG).unwrap();
    let place = located(cache.path(), archive.path(), date);
    assert_day_matches(&place, archive.path(), date);
}

#[test]
fn the_bytes_do_not_depend_on_the_limit_or_the_pass() {
    let archive = tempfile::tempdir().unwrap();
    let date = respaced_day(archive.path(), &[(0, 0), (1, 1_500_000), (2, 2_400_000)]);
    let (first, second) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let narrow = narrowest(archive.path(), date, ENCODINGS[1]);
    let cache = tempfile::tempdir().unwrap();
    let build = Build::begin(cache.path(), archive.path(), date, "sized", LIMIT).unwrap();
    let files = files_of_day(archive.path(), nifty(), date).unwrap();
    let axes = scan_day_axes(&files);
    let grid = SourceGrid::chain(&axes, &registry(), LIMIT).unwrap();
    let shape = Shape::of(&grid).unwrap();
    let job = |limit| Job {
        build: &build,
        encoding: ENCODINGS[1],
        limit,
        stop: &|| false,
    };
    assert_eq!(fields_per_pass(&job(narrow), &grid, shape).unwrap(), 1);
    assert!(fields_per_pass(&job(BIG), &grid, shape).unwrap() >= WIRE_ORDER.len());
    let wide = publish(first.path(), archive.path(), date, ENCODINGS[1], BIG).unwrap();
    let thin = publish(second.path(), archive.path(), date, ENCODINGS[1], narrow).unwrap();
    assert_eq!(wide.1.files, thin.1.files);
}

#[test]
fn a_limit_below_one_block_and_its_buffers_is_refused_and_publishes_nothing() {
    let archive = fixtures().join("archive");
    let date = date!(2026 - 10 - 29);
    let cache = tempfile::tempdir().unwrap();
    let limit = narrowest(&archive, date, ENCODINGS[0]) - 1;
    let error = publish(cache.path(), &archive, date, ENCODINGS[0], limit).unwrap_err();
    assert_eq!(error.kind(), "block", "{error}");
    let catalog = Catalog::open(cache.path(), LIMIT).unwrap();
    assert!(
        catalog
            .lookup(date, "INDICES/NIFTY", &archive, true)
            .unwrap()
            .is_none()
    );
}

#[test]
fn a_stop_request_ends_the_transcode_before_any_publication() {
    let archive = fixtures().join("archive");
    let date = date!(2026 - 10 - 29);
    let cache = tempfile::tempdir().unwrap();
    let build = Build::begin(cache.path(), &archive, date, "stopped", LIMIT).unwrap();
    let job = Job {
        build: &build,
        encoding: ENCODINGS[0],
        limit: BIG,
        stop: &|| true,
    };
    let error = transcode_chain(&job, nifty(), &registry()).unwrap_err();
    assert_eq!(error.kind(), "stopped");
    assert!(!cache.path().join("v1/manifest.json").exists());
    assert!(build.directory().exists());
}

#[test]
fn a_captured_zero_quantity_stays_known_and_a_zero_price_stays_unknown() {
    let archive = fixtures().join("archive");
    let date = date!(2026 - 09 - 01);
    let cache = tempfile::tempdir().unwrap();
    publish(cache.path(), &archive, date, ENCODINGS[0], BIG).unwrap();
    let place = located(cache.path(), &archive, date);
    let grid = read_grid(&place, date);
    let (mut zeros, mut unknown_quantities, mut unknown_prices) = (0, 0, 0);
    for field in WIRE_ORDER {
        let stored = Stored::open(&place, field);
        for capture in &grid.captures {
            let (block, row) = stored.block_of(capture.second);
            let ids = grid.axis(capture.second).unwrap().ids().collect::<Vec<_>>();
            for id in &ids[2..] {
                let at = grid.ids().binary_search(id).unwrap() as u32;
                match field {
                    Column::Price(_) => {
                        let price = block.price(at, row).unwrap();
                        assert_ne!(price, Some(0));
                        unknown_prices += usize::from(price.is_none());
                    }
                    Column::Quantity(_) => {
                        let quantity = block.quantity(at, row).unwrap();
                        zeros += usize::from(quantity == Some(0));
                        unknown_quantities += usize::from(quantity.is_none());
                    }
                }
            }
        }
    }
    assert_eq!(unknown_quantities, 0);
    assert!(zeros > 0, "the fixture holds no captured zero quantity");
    assert!(unknown_prices > 0, "the fixture holds no zero price");
}
