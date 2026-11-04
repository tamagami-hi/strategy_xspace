use super::*;
use crate::archive::chain::plan::kept_positions;
use crate::archive::layout::matrix_day_files;
use crate::archive::matrix::scan::{MatrixSegmentScan, scan_matrix_stream};
use crate::archive::source;
use crate::archive::support::fixtures;
use crate::registry::log::read_log;
use crate::store::codec::Codec;
use crate::store::column::{ColumnFile, Encoding};
use crate::store::layout::Orientation;
use crate::store::manifest::DayManifest;
use crate::store::manifest::tests::LIMIT;
use crate::store::publication::{Build, Catalog, Expected, LocatedSource};
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use time::macros::date;

const BIG: usize = 64 * 1024 * 1024;

fn registry() -> Registry {
    read_log(&fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap()).registry
}

fn published(cache: &Path, kind: MatrixKind, encoding: Encoding) -> LocatedSource {
    let (archive, date) = (fixtures().join("matrix"), date!(2026 - 10 - 29));
    let build = Build::begin(cache, &archive, date, "matrix", LIMIT).unwrap();
    let job = Job {
        build: &build,
        encoding,
        limit: BIG,
        stop: &|| false,
    };
    let (source, manifest) = transcode_matrix(&job, kind, &registry()).unwrap();
    let sources = BTreeMap::from([(source, manifest)]);
    let day = DayManifest::new(date, 1_793_245_600_000, sources).unwrap();
    build.publish(&day, Expected::Absent).unwrap();
    Catalog::open(cache, LIMIT)
        .unwrap()
        .lookup(date, kind.folder(), &archive, false)
        .unwrap()
        .unwrap()
}

fn read_grid(place: &LocatedSource, kind: MatrixKind) -> SourceGrid {
    let file = |name: &str| fs::read(place.file(name).unwrap()).unwrap();
    let (grid, times, securities) = (file("grid.bin"), file("ts_ms.col"), file("securities.bin"));
    SourceGrid::read(
        kind.folder(),
        date!(2026 - 10 - 29),
        &place.manifest,
        [&grid, &times, &securities],
        LIMIT,
    )
    .unwrap()
}

fn expected(frame: &MatrixFrame<'_>, field: MatrixField, leg: Leg, row: usize) -> Option<i128> {
    match field {
        MatrixField::Price(price) => frame.price(leg, price, row).map(i128::from),
        MatrixField::Quantity(quantity) => frame.quantity(leg, quantity, row).map(i128::from),
        MatrixField::Depth(side, DepthField::Price, level) => {
            frame.depth_price(leg, side, level, row).map(i128::from)
        }
        MatrixField::Depth(side, DepthField::Quantity, level) => {
            frame.depth_quantity(leg, side, level, row).map(i128::from)
        }
        MatrixField::Depth(side, DepthField::Orders, level) => {
            frame.depth_orders(leg, side, level, row).map(i128::from)
        }
    }
}

fn stored(block: &Block, field: MatrixField, security: u32, row: u32) -> Option<i128> {
    match field.kind() {
        Kind::Price => block.price(security, row).unwrap().map(i128::from),
        Kind::Quantity => block.quantity(security, row).unwrap().map(i128::from),
    }
}

fn assert_source_matches(place: &LocatedSource, kind: MatrixKind) {
    let root = fixtures().join("matrix");
    let files = matrix_day_files(&root, kind, date!(2026 - 10 - 29))
        .unwrap()
        .unwrap();
    let scan = scan_matrix_day(&files);
    let grid = read_grid(place, kind);
    let columns: Vec<(MatrixField, Vec<u8>)> = MatrixField::all()
        .into_iter()
        .map(|field| {
            let path = place.file(&format!("{}.col", field.name())).unwrap();
            (field, fs::read(path).unwrap())
        })
        .collect();
    let mut compared = 0;
    for (segment, file) in files.segments.iter().enumerate() {
        let kept = kept_positions(&scan.kept, segment, scan.segments[segment].entries.len());
        let mut position = 0;
        let mut again = MatrixSegmentScan::empty(file);
        scan_matrix_stream(
            &mut again,
            source::open(&file.path).unwrap().reader,
            kind,
            date!(2026 - 10 - 29),
            &mut |_, payload, header| {
                let at = kept[position];
                position += 1;
                let Some(at) = at else {
                    return;
                };
                let frame = MatrixFrame::validated(payload, header);
                let second = grid.captures[at].second;
                let rows = grid.axis(second).unwrap().rows().unwrap();
                let listed: BTreeSet<u32> = grid.axis(second).unwrap().ids().collect();
                for (field, bytes) in &columns {
                    let column = ColumnFile::parse(&bytes[..]).unwrap();
                    let block = column.block(0, BIG).unwrap();
                    let row_in_block = second - column.shape().first;
                    for (row, ids) in rows.iter().enumerate() {
                        assert_eq!(ids.symbol, header.rows[row].symbol);
                        for leg in Leg::ALL {
                            let id = match leg.future_slot() {
                                None => Some(ids.spot),
                                Some(slot) => ids.future(slot).map(|(_, id)| id),
                            };
                            let Some(id) = id else {
                                assert_eq!(expected(&frame, *field, leg, row), None);
                                continue;
                            };
                            let security = grid.ids().binary_search(&id).unwrap() as u32;
                            assert_eq!(
                                stored(&block, *field, security, row_in_block),
                                expected(&frame, *field, leg, row),
                                "{} {} {:?}",
                                field.name(),
                                ids.symbol,
                                leg
                            );
                            compared += 1;
                        }
                    }
                    for (security, id) in grid.ids().iter().enumerate() {
                        if !listed.contains(id) {
                            assert_eq!(stored(&block, *field, security as u32, row_in_block), None);
                        }
                    }
                }
            },
        );
    }
    assert!(compared > 0);
}

#[test]
fn the_fields_are_every_column_of_the_archive_by_their_fixed_names() {
    let names: Vec<String> = MatrixField::all().iter().map(|f| f.name()).collect();
    assert_eq!(names.len(), 41);
    assert_eq!(names.iter().collect::<BTreeSet<_>>().len(), 41);
    assert_eq!(
        names[..17],
        [
            "ltp",
            "ohlc_open",
            "ohlc_high",
            "ohlc_low",
            "ohlc_close",
            "oi",
            "volume",
            "buy_quantity",
            "sell_quantity",
            "oi_day_high",
            "oi_day_low",
            "bid",
            "bid_qty",
            "bid_orders_0",
            "ask",
            "ask_qty",
            "ask_orders_0",
        ]
    );
    assert_eq!(
        names[17..23],
        [
            "bid_price_1",
            "bid_qty_1",
            "bid_orders_1",
            "ask_price_1",
            "ask_qty_1",
            "ask_orders_1",
        ]
    );
    assert_eq!(names[40], "ask_orders_4");
}

#[test]
fn every_cell_of_every_field_equals_the_frames_in_both_matrices_and_orientations() {
    for orientation in [Orientation::SecurityMajor, Orientation::SecondMajor] {
        for kind in [MatrixKind::Stocks, MatrixKind::IndexFno] {
            let cache = tempfile::tempdir().unwrap();
            let encoding = Encoding {
                capacity: 1024,
                orientation,
                codec: Codec::Lz4,
            };
            let place = published(cache.path(), kind, encoding);
            assert_eq!(place.manifest.files.len(), 41 + 3);
            assert!(!place.manifest.axis_untrusted);
            assert_source_matches(&place, kind);
        }
    }
}

#[test]
fn a_second_segment_keeps_its_own_row_order_and_ids() {
    let cache = tempfile::tempdir().unwrap();
    let encoding = Encoding {
        capacity: 3600,
        orientation: Orientation::SecondMajor,
        codec: Codec::ZstdLevel1,
    };
    let place = published(cache.path(), MatrixKind::Stocks, encoding);
    let grid = read_grid(&place, MatrixKind::Stocks);
    assert!(grid.axes.len() > 1, "the fixture day has one axis");
    assert_ne!(grid.axes[0], grid.axes[1]);
    assert_eq!(place.manifest.provenance.len(), 2);
}
