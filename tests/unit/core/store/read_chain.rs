use super::*;
use crate::archive::chain::columns::{QuantityField, WIRE_ORDER};
use crate::archive::chain::plan::{files_of_day, plan_day};
use crate::archive::layout::Underlying;
use crate::archive::support::write_day_file;
use crate::registry::register::register_archive;
use crate::registry::writer::RegistryWriter;
use crate::store::codec::Codec;
use crate::store::column::Encoding;
use crate::store::layout::Orientation;
use crate::store::manifest::tests::LIMIT;
use crate::store::publication::{Build, Catalog, Expected};
use crate::store::read::tests::assert_same_chain;
use crate::store::transcode::Job;
use crate::store::transcode_day::transcode_day;
use std::path::Path;
use time::Date;
use time::macros::date;

const BIG: usize = 64 * 1024 * 1024;
const DAY: Date = date!(2026 - 10 - 28);
const OPEN_MS: u64 = 1_793_159_100_000;
const NOW_MS: u64 = 1_793_245_600_000;
const NARROW: [i64; 3] = [2_400_000, 2_405_000, 2_410_000];
const WIDE: [i64; 5] = [2_395_000, 2_400_000, 2_405_000, 2_410_000, 2_415_000];
const FRAMES: [(u64, bool); 13] = [
    (0, false),
    (1, false),
    (400, true),
    (401, false),
    (1_022, true),
    (1_023, true),
    (1_024, false),
    (1_025, true),
    (1_700, false),
    (3_100, true),
    (3_101, false),
    (4_095, false),
    (4_100, true),
];

fn cell(frame: usize, side: usize, vector: usize, position: usize) -> i64 {
    let value = 100_000 + frame as i64 * 1_000 + vector as i64 * 20 + side as i64 * 7;
    let every = if WIRE_ORDER[vector].is_price() { 5 } else { 6 };
    if (frame + vector + position).is_multiple_of(every) {
        0
    } else {
        value + position as i64
    }
}

fn frame(index: usize, offset: u64, strikes: &[i64]) -> Vec<u8> {
    let mut frame = 1u32.to_le_bytes().to_vec();
    frame.extend((OPEN_MS + offset * 1_000).to_le_bytes());
    frame.extend(0u64.to_le_bytes());
    frame.extend((2_400_000 + index as i64 * 50).to_le_bytes());
    frame.extend((1_200 + index as i64).to_le_bytes());
    for side in 0..2 {
        for vector in 0..WIRE_ORDER.len() {
            frame.extend((strikes.len() as u64).to_le_bytes());
            for position in 0..strikes.len() {
                frame.extend(cell(index, side, vector, position).to_le_bytes());
            }
        }
        if side == 0 {
            frame.extend((strikes.len() as u64).to_le_bytes());
            for strike in strikes {
                frame.extend(strike.to_le_bytes());
            }
        }
    }
    frame
}

fn archive_over_blocks() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    let frames: Vec<Vec<u8>> = FRAMES
        .iter()
        .enumerate()
        .map(|(index, (offset, wide))| {
            frame(index, *offset, if *wide { &WIDE[..] } else { &NARROW[..] })
        })
        .collect();
    let frames: Vec<&[u8]> = frames.iter().map(Vec::as_slice).collect();
    write_day_file(root.path(), "NIFTY", "2026-10-28", "2026-11-03", &frames);
    root
}

fn stored_in(
    cache: &Path,
    archive: &Path,
    writer: &RegistryWriter,
    orientation: Orientation,
) -> StoredSource {
    let build = Build::begin(cache, archive, DAY, "order", LIMIT).unwrap();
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
    transcode_day(&job, writer.registry(), NOW_MS, Expected::Absent).unwrap();
    let catalog = Catalog::open(cache, LIMIT).unwrap();
    let place = catalog
        .locate(DAY, "INDICES/NIFTY", archive, false)
        .unwrap()
        .unwrap();
    StoredSource::open(place, "INDICES/NIFTY", DAY, BIG).unwrap()
}

#[test]
fn a_day_over_five_blocks_with_an_axis_that_changes_and_returns_reads_as_the_archive_does() {
    let archive = archive_over_blocks();
    let registry = tempfile::tempdir().unwrap();
    let mut writer = RegistryWriter::open(registry.path()).unwrap();
    register_archive(archive.path(), &mut writer).unwrap();
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let subset = [
        Column::Quantity(QuantityField::Oi),
        Column::Price(PriceField::Ask),
    ];
    for orientation in [Orientation::SecurityMajor, Orientation::SecondMajor] {
        let cache = tempfile::tempdir().unwrap();
        let source = stored_in(cache.path(), archive.path(), &writer, orientation);
        assert_eq!(source.grid().axes.len(), 10);
        for columns in [&WIRE_ORDER[..], &subset[..], &[][..]] {
            let day = source.plan_chain(columns).unwrap().build().unwrap();
            let files = files_of_day(archive.path(), nifty, DAY).unwrap();
            let expected = plan_day(files, columns).unwrap().build().unwrap();
            assert_eq!(day.len(), FRAMES.len());
            assert_same_chain(&day, &expected, columns);
            assert_eq!(day.spot(12), Some(2_400_600));
            assert_eq!(day.vix(9), Some(1_209));
        }
    }
}
