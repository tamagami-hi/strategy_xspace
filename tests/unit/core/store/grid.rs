use super::*;
use crate::archive::chain::axes::scan_day_axes;
use crate::archive::layout::{MatrixKind, parse_date};
use crate::archive::matrix::scan::{MatrixDayScan, scan_matrix_day};
use crate::archive::matrix::support::{matrix_day, matrix_file};
use crate::archive::support::{day, day_files, fixtures, manifest_kept_axes};
use crate::backtest::support::golden::key_text;
use crate::instrument::InstrumentKey;
use crate::registry::log::{Tail, read_log};
use crate::store::codec::Codec;
use crate::store::layout::{Layout, Orientation, SYSTEM_JOB_BYTES};
use serde_json::Value;
use time::macros::date;

const LIMIT: usize = 1024 * 1024;
const OPEN: u32 = 9 * 3600 + 15 * 60;
const STOCK_273: &str = "EQ:NSE:RELIANCE";
const FUTURE_270: &str = "SFUT:NFO:M&M:2026-11-24";
const ABB_280: &str = "EQ:NSE:ABB";
const ABB_281: &str = "SFUT:NFO:ABB:2026-11-24";

fn built(result: Result<SourceGrid, GridError>) -> SourceGrid {
    assert!(result.is_ok(), "source grid was refused: {result:?}");
    result.unwrap()
}

fn chain(date: &str) -> SourceGrid {
    let axes = scan_day_axes(&day_files(day("archive", "NIFTY", date)));
    built(SourceGrid::chain(&axes, LIMIT))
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

fn key(text: &str) -> InstrumentKey {
    InstrumentKey::parse(text).unwrap()
}

fn slot(grid: &SourceGrid, text: &str) -> u32 {
    grid.keys()
        .slot(&key(text))
        .unwrap_or_else(|| panic!("{} holds no {text}", grid.source()))
}

fn spelled(grid: &SourceGrid) -> Vec<String> {
    grid.keys().keys().iter().map(ToString::to_string).collect()
}

fn golden_keys(golden: &str, source: &str, date: time::Date) -> Vec<String> {
    let bytes = std::fs::read(fixtures().join("registry").join(golden)).unwrap();
    let read = read_log(&bytes);
    assert_eq!(read.tail, Tail::Clean);
    let registry = read.registry;
    let (_, ids) = registry
        .source_days(source)
        .find(|(held, _)| *held == date)
        .unwrap_or_else(|| panic!("{golden} has no {source} {date}"));
    let keys: std::collections::BTreeMap<u32, String> = registry
        .keys()
        .map(|(id, key)| (id, key_text(key)))
        .collect();
    let mut texts: Vec<String> = ids.iter().map(|id| keys[id].clone()).collect();
    texts.sort();
    texts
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
            let mut ids = vec![
                slot(&grid, "IDX:NSE:NIFTY"),
                slot(&grid, "IDX:NSE:INDIAVIX"),
            ];
            for strike in &strikes {
                for side in ["CE", "PE"] {
                    ids.push(slot(
                        &grid,
                        &format!("OPT:NFO:NIFTY:{expiry}:{strike}:{side}"),
                    ));
                }
            }
            let axis = grid.axis(at).unwrap();
            assert_eq!(axis.strikes(), Some(strikes.as_slice()));
            assert_eq!(axis.expiry(), parse_date(expiry));
            assert_eq!(axis.slots().collect::<Vec<_>>(), ids);
            assert_eq!(grid.timestamp_ms(at), Some(timestamp));
            expected.push((at, ids));
        }
        let first = expected.first().unwrap().0;
        let last = expected.last().unwrap().0;
        assert_eq!(grid.bounds(), Some((first, last)));
        let slots = grid.keys().len() as u32;
        for sid in 0..slots {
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
        assert!(!grid.present(slots, first));
        assert_eq!(grid.presence_bitmap(slots), None);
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
            grid.keys().len() as u32,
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
            for security in 0..layout.securities() {
                for offset in 0..layout.seconds() {
                    assert_eq!(
                        decoded.quantity(security, offset).unwrap(),
                        grid.present(security, first + offset).then_some(u64::MAX)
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
        LIMIT,
    ));
    let layout = Layout::new(
        3600,
        7,
        grid.keys().len() as u32,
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
            Block::prices(layout, &vec![Some(0); grid.keys().len() * 7]).unwrap(),
        )
        .unwrap();
    let stock = slot(&grid, STOCK_273);
    let future = slot(&grid, FUTURE_270);
    let abb = slot(&grid, ABB_280);
    assert!(grid.present(stock, OPEN + 1));
    assert!(grid.present(future, OPEN + 1));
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
            SourceGrid::chain(&axes, limit),
            Err(GridError::Block(Error::BufferLimit { .. }))
        ));
        assert!(matches!(
            SourceGrid::matrix(&matrix_scan("matrix", MatrixKind::Stocks), limit),
            Err(GridError::Block(Error::BufferLimit { .. }))
        ));
    }
}

#[test]
fn an_unclassified_index_or_a_symbol_no_key_holds_is_refused_not_assigned() {
    let mut scan = matrix_scan("matrix", MatrixKind::IndexFno);
    scan.segments[0].header.as_mut().unwrap().rows[0].symbol = "NOTANINDEX".to_string();
    let error = SourceGrid::matrix(&scan, LIMIT).unwrap_err();
    assert_eq!(error.kind(), "unclassified");
    assert_eq!(
        error.to_string(),
        "NOTANINDEX has no classifier row, so it has no key"
    );
    let mut scan = matrix_scan("matrix", MatrixKind::Stocks);
    scan.segments[0].header.as_mut().unwrap().rows[0].symbol = "S".repeat(16);
    let error = SourceGrid::matrix(&scan, LIMIT).unwrap_err();
    assert_eq!(error.kind(), "key");
    assert!(matches!(error, GridError::Key(_)), "{error:?}");
}

#[test]
fn a_noncanonical_capture_grid_is_refused_never_sorted_or_repaired() {
    let mut scan = matrix_scan("matrix", MatrixKind::Stocks);
    scan.kept.swap(0, 1);
    assert_eq!(SourceGrid::matrix(&scan, LIMIT).unwrap_err().kind(), "grid");
    let mut scan = matrix_scan("matrix", MatrixKind::Stocks);
    scan.kept[1].timestamp_ms = scan.kept[0].timestamp_ms;
    assert_eq!(SourceGrid::matrix(&scan, LIMIT).unwrap_err().kind(), "grid");
}

#[test]
fn block_windows_and_security_dimensions_cannot_be_substituted() {
    let grid = chain("2026-10-29");
    let layout = Layout::new(
        1024,
        3,
        grid.keys().len() as u32,
        Orientation::SecurityMajor,
        LIMIT,
    )
    .unwrap();
    let block = || Block::quantities(layout, &vec![Some(0); grid.keys().len() * 3]).unwrap();
    assert!(grid.mask_block(OPEN - 1, block()).is_err());
    assert!(grid.mask_block(OPEN + 1, block()).is_err());
    let foreign = Layout::new(1024, 3, 1, Orientation::SecurityMajor, LIMIT).unwrap();
    assert!(
        grid.mask_block(OPEN, Block::quantities(foreign, &[Some(0); 3]).unwrap())
            .is_err()
    );
}

#[test]
fn chain_slots_follow_the_axis_order() {
    let mut later = 0;
    for date in ["2026-10-29", "2026-08-27", "2026-08-31", "2026-09-01"] {
        let grid = chain(date);
        let written = day("archive", "NIFTY", date);
        let expiry = written["expiry_date"].as_str().unwrap();
        let mut expected = vec!["IDX:NSE:NIFTY".to_string(), "IDX:NSE:INDIAVIX".to_string()];
        let axes = manifest_kept_axes(written);
        for strikes in &axes {
            for strike in strikes {
                for side in ["CE", "PE"] {
                    let text = format!("OPT:NFO:NIFTY:{expiry}:{strike}:{side}");
                    if !expected.contains(&text) {
                        expected.push(text);
                    }
                }
            }
        }
        assert_eq!(spelled(&grid), expected, "{date}");
        assert_eq!(&expected[..2], ["IDX:NSE:NIFTY", "IDX:NSE:INDIAVIX"]);
        let first = 2 + 2 * axes[0].len();
        for (position, strike) in axes[0].iter().enumerate() {
            let at = 2 + 2 * position;
            assert_eq!(expected[at], format!("OPT:NFO:NIFTY:{expiry}:{strike}:CE"));
            assert_eq!(
                expected[at + 1],
                format!("OPT:NFO:NIFTY:{expiry}:{strike}:PE")
            );
        }
        let opened = grid.bounds().unwrap().0;
        let slots: Vec<u32> = grid.axis(opened).unwrap().slots().collect();
        assert_eq!(slots, (0..first as u32).collect::<Vec<_>>(), "{date}");
        let met: Vec<u32> = (opened..=grid.bounds().unwrap().1)
            .filter_map(|second| grid.axis(second))
            .flat_map(|axis| axis.slots().collect::<Vec<_>>())
            .filter(|slot| *slot as usize >= first)
            .collect();
        if let Some(next) = met.first() {
            assert_eq!(*next as usize, first, "{date}");
            later += 1;
        }
        let mut sorted = spelled(&grid);
        sorted.sort();
        let date = crate::archive::layout::parse_date(date).unwrap();
        assert_eq!(sorted, golden_keys("registry.v1.log", grid.source(), date));
    }
    assert!(
        later > 0,
        "no fixture day meets a new strike in a later axis"
    );
}

#[test]
fn matrix_slots_follow_the_header_rows() {
    for kind in MatrixKind::ALL {
        let scan = matrix_scan("matrix", kind);
        let grid = built(SourceGrid::matrix(&scan, LIMIT));
        let mut expected: Vec<String> = Vec::new();
        let mut seen = Vec::new();
        for frame in &scan.kept {
            if seen.contains(&frame.segment) {
                continue;
            }
            seen.push(frame.segment);
            for row in &scan.segments[frame.segment].header.as_ref().unwrap().rows {
                let (spot, futures) = match (kind, row.symbol.as_str()) {
                    (MatrixKind::Stocks, symbol) => (format!("EQ:NSE:{symbol}"), "SFUT:NFO"),
                    (MatrixKind::IndexFno, "SENSEX") => ("IDX:BSE:SENSEX".to_string(), "FUT:BFO"),
                    (MatrixKind::IndexFno, symbol) => (format!("IDX:NSE:{symbol}"), "FUT:NFO"),
                };
                let mut texts = vec![spot];
                for future in &row.futures {
                    texts.push(format!("{futures}:{}:{}", row.symbol, future.expiry));
                }
                for text in texts {
                    if !expected.contains(&text) {
                        expected.push(text);
                    }
                }
            }
        }
        assert_eq!(spelled(&grid), expected, "{kind:?}");
        let mut sorted = expected;
        sorted.sort();
        assert_eq!(
            sorted,
            golden_keys(
                "registry.v1.matrix.log",
                kind.folder(),
                date!(2026 - 10 - 29)
            ),
            "{kind:?}"
        );
    }
}

#[path = "grid_sources.rs"]
mod sources;
