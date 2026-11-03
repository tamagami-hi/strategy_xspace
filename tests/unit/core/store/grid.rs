use super::*;
use crate::archive::chain::axes::scan_day_axes;
use crate::archive::layout::{MatrixKind, parse_date};
use crate::archive::matrix::scan::{MatrixDayScan, scan_matrix_day};
use crate::archive::matrix::support::{matrix_day, matrix_file};
use crate::archive::support::{day, day_files, fixtures, manifest_kept_axes};
use crate::registry::log::{Tail, read_log};
use crate::registry::table::Registry;
use crate::store::codec::Codec;
use crate::store::layout::{Layout, Orientation, SYSTEM_JOB_BYTES};
use serde_json::Value;
use time::macros::date;

const LIMIT: usize = 1024 * 1024;
const OPEN: u32 = 9 * 3600 + 15 * 60;

fn registry() -> Registry {
    let bytes = std::fs::read(fixtures().join("registry/registry.v1.matrix.log")).unwrap();
    let read = read_log(&bytes);
    assert_eq!(read.tail, Tail::Clean);
    read.registry
}

fn built(result: Result<SourceGrid, GridError>) -> SourceGrid {
    assert!(result.is_ok(), "source grid was refused: {result:?}");
    result.unwrap()
}

fn chain(date: &str) -> SourceGrid {
    let axes = scan_day_axes(&day_files(day("archive", "NIFTY", date)));
    built(SourceGrid::chain(&axes, &registry(), LIMIT))
}

fn matrix_scan(root: &str, kind: MatrixKind) -> MatrixDayScan {
    let files = crate::archive::layout::matrix_day_files(
        &fixtures().join(root),
        kind,
        date!(2026 - 10 - 29),
    )
    .unwrap()
    .unwrap();
    scan_matrix_day(&files)
}

fn id(registry: &Registry, spelling: &str) -> u32 {
    registry
        .keys()
        .find(|(_, key)| key.spelling() == spelling)
        .unwrap_or_else(|| panic!("golden registry misses {spelling}"))
        .0
}

fn second(timestamp: u64) -> u32 {
    ((timestamp / 1000 % 86_400 + 19_800) % 86_400) as u32
}

fn refused_count(written: &Value) -> u64 {
    written["refused"]
        .as_object()
        .unwrap()
        .values()
        .map(|value| value.as_u64().unwrap())
        .sum()
}

#[test]
fn chain_grids_match_every_own_timestamp_axis_and_presence_bit_in_the_writer_manifest() {
    let registry = registry();
    for date in ["2026-08-27", "2026-08-31", "2026-09-01", "2026-10-29"] {
        let written = day("archive", "NIFTY", date);
        let grid = chain(date);
        let kept = written["kept"].as_array().unwrap();
        let axes = manifest_kept_axes(written);
        let expiry = written["expiry_date"].as_str().unwrap();
        let mut expected = Vec::new();
        assert_eq!(grid.source(), "INDICES/NIFTY");
        assert_eq!(grid.date(), parse_date(date).unwrap());
        assert_eq!(grid.len(), kept.len());
        assert!(!grid.is_empty());
        assert_eq!(
            grid.axis_untrusted(),
            written["axis_untrusted"].as_bool().unwrap()
        );
        assert_eq!(grid.duplicates(), written["duplicates"].as_u64().unwrap());
        assert_eq!(grid.refused_frames(), refused_count(written));
        for (capture, strikes) in kept.iter().zip(axes) {
            let timestamp = capture["timestamp_ms"].as_u64().unwrap();
            let at = second(timestamp);
            let mut ids = vec![1, 2];
            for strike in &strikes {
                for side in ["CE", "PE"] {
                    ids.push(id(
                        &registry,
                        &format!("OPT:NFO:NIFTY:{expiry}:{strike}:{side}"),
                    ));
                }
            }
            let axis = grid.axis(at).unwrap();
            assert_eq!(axis.strikes(), Some(strikes.as_slice()));
            assert_eq!(axis.expiry(), parse_date(expiry));
            assert_eq!(axis.ids().collect::<Vec<_>>(), ids);
            assert_eq!(grid.timestamp_ms(at), Some(timestamp));
            expected.push((at, ids));
        }
        let first = expected.first().unwrap().0;
        let last = expected.last().unwrap().0;
        assert_eq!(grid.bounds(), Some((first, last)));
        for &sid in grid.ids() {
            let mut mask = vec![0u8; ((last - first + 1) as usize).div_ceil(8)];
            for at in first..=last {
                let present = expected
                    .iter()
                    .any(|(captured, ids)| *captured == at && ids.contains(&sid));
                assert_eq!(grid.present(sid, at), present, "{date} {sid} {at}");
                if present {
                    let bit = (at - first) as usize;
                    mask[bit / 8] |= 1 << (bit % 8);
                }
                if !expected.iter().any(|(captured, _)| *captured == at) {
                    assert_eq!(grid.timestamp_ms(at), None);
                    assert_eq!(grid.axis(at), None);
                }
            }
            assert_eq!(grid.presence_bitmap(sid), Some(mask.as_slice()));
        }
        assert!(!grid.present(0, first));
        assert_eq!(grid.presence_bitmap(0), None);
        assert_eq!(grid.timestamp_ms(first - 1), None);
        assert_eq!(grid.timestamp_ms(last + 1), None);
    }
}

#[test]
fn presence_masks_clear_only_missing_cells_in_both_explicit_block_orientations() {
    let grid = chain("2026-09-01");
    let (first, last) = grid.bounds().unwrap();
    for orientation in [Orientation::SecurityMajor, Orientation::SecondMajor] {
        let layout = Layout::new(
            1024,
            last - first + 1,
            grid.ids().len() as u32,
            orientation,
            LIMIT,
        )
        .unwrap();
        let values = vec![Some(u64::MAX); layout.securities() as usize * layout.seconds() as usize];
        let block = grid
            .mask_block(first, Block::quantities(layout, &values).unwrap())
            .unwrap();
        for codec in [Codec::Lz4, Codec::ZstdLevel1] {
            let bytes = block.encode(codec, LIMIT).unwrap();
            let decoded = Block::decode(&bytes, LIMIT).unwrap();
            for (security, &sid) in grid.ids().iter().enumerate() {
                for offset in 0..layout.seconds() {
                    assert_eq!(
                        decoded.quantity(security as u32, offset).unwrap(),
                        grid.present(sid, first + offset).then_some(u64::MAX)
                    );
                }
            }
            assert_eq!(decoded.layout(), layout);
        }
    }
}

#[test]
fn listed_zero_prices_and_quantities_do_not_change_security_presence() {
    let grid = built(SourceGrid::matrix(
        &matrix_scan("matrix", MatrixKind::Stocks),
        &registry(),
        LIMIT,
    ));
    let layout = Layout::new(
        3600,
        7,
        grid.ids().len() as u32,
        Orientation::SecondMajor,
        LIMIT,
    )
    .unwrap();
    let values = vec![Some(0); layout.securities() as usize * 7];
    let quantities = grid
        .mask_block(OPEN, Block::quantities(layout, &values).unwrap())
        .unwrap();
    let prices = grid
        .mask_block(
            OPEN,
            Block::prices(layout, &vec![Some(0); grid.ids().len() * 7]).unwrap(),
        )
        .unwrap();
    let stock = grid.ids().binary_search(&273).unwrap() as u32;
    let future = grid.ids().binary_search(&270).unwrap() as u32;
    let abb = grid.ids().binary_search(&280).unwrap() as u32;
    assert!(grid.present(273, OPEN + 1));
    assert!(grid.present(270, OPEN + 1));
    assert_eq!(prices.price(stock, 1).unwrap(), None);
    assert_eq!(quantities.quantity(future, 1).unwrap(), Some(0));
    assert_eq!(quantities.quantity(abb, 0).unwrap(), None);
    assert_eq!(quantities.quantity(abb, 2).unwrap(), Some(0));
}

#[test]
fn metadata_allocation_limits_are_explicit_and_checked_before_building() {
    let axes = scan_day_axes(&day_files(day("archive", "NIFTY", "2026-09-01")));
    for limit in [0, SYSTEM_JOB_BYTES + 1] {
        assert!(matches!(
            SourceGrid::chain(&axes, &registry(), limit),
            Err(GridError::Block(Error::BufferLimit { .. }))
        ));
        assert!(matches!(
            SourceGrid::matrix(
                &matrix_scan("matrix", MatrixKind::Stocks),
                &registry(),
                limit
            ),
            Err(GridError::Block(Error::BufferLimit { .. }))
        ));
    }
}

#[test]
fn missing_source_registration_and_missing_frame_identities_are_refused_not_assigned() {
    let axes = scan_day_axes(&day_files(day("archive", "NIFTY", "2026-09-01")));
    assert_eq!(
        SourceGrid::chain(&axes, &Registry::default(), LIMIT)
            .unwrap_err()
            .kind(),
        "unregistered"
    );
    let mut scan = matrix_scan("matrix", MatrixKind::Stocks);
    scan.segments[1].header.as_mut().unwrap().rows[0].futures[0].expiry = date!(2026 - 11 - 25);
    let error = SourceGrid::matrix(&scan, &registry(), LIMIT).unwrap_err();
    assert_eq!(error.kind(), "identity");
    assert!(error.to_string().contains("FUT:NFO:ABB:2026-11-25"));
}

#[test]
fn a_noncanonical_capture_grid_is_refused_never_sorted_or_repaired() {
    let mut scan = matrix_scan("matrix", MatrixKind::Stocks);
    scan.kept.swap(0, 1);
    assert_eq!(
        SourceGrid::matrix(&scan, &registry(), LIMIT)
            .unwrap_err()
            .kind(),
        "grid"
    );
    let mut scan = matrix_scan("matrix", MatrixKind::Stocks);
    scan.kept[1].timestamp_ms = scan.kept[0].timestamp_ms;
    assert_eq!(
        SourceGrid::matrix(&scan, &registry(), LIMIT)
            .unwrap_err()
            .kind(),
        "grid"
    );
}

#[test]
fn block_windows_and_security_dimensions_cannot_be_substituted() {
    let grid = chain("2026-10-29");
    let layout = Layout::new(
        1024,
        3,
        grid.ids().len() as u32,
        Orientation::SecurityMajor,
        LIMIT,
    )
    .unwrap();
    let block = || Block::quantities(layout, &vec![Some(0); grid.ids().len() * 3]).unwrap();
    assert!(grid.mask_block(OPEN - 1, block()).is_err());
    assert!(grid.mask_block(OPEN + 1, block()).is_err());
    let foreign = Layout::new(1024, 3, 1, Orientation::SecurityMajor, LIMIT).unwrap();
    assert!(
        grid.mask_block(OPEN, Block::quantities(foreign, &[Some(0); 3]).unwrap())
            .is_err()
    );
}

#[path = "grid_sources.rs"]
mod sources;
