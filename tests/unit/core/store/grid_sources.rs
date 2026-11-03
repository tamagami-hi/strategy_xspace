use super::*;
use crate::registry::matrix::{MatrixDerived, derive_matrix};

#[test]
fn matrix_grids_retain_each_captured_frames_own_row_order_future_slots_and_expiries() {
    let registry = registry();
    for kind in MatrixKind::ALL {
        let written = matrix_day("matrix", kind.folder());
        let grid = built(SourceGrid::matrix(
            &matrix_scan("matrix", kind),
            &registry,
            LIMIT,
        ));
        assert_eq!(grid.source(), kind.folder());
        assert!(!grid.axis_untrusted());
        assert_eq!(grid.duplicates(), written["duplicates"].as_u64().unwrap());
        assert_eq!(grid.refused_frames(), refused_count(written));
        for captured in written["kept"].as_array().unwrap() {
            let file = matrix_file(&format!("matrix/{}", captured["file"].as_str().unwrap()));
            let refs = file["tickvault_reader"]["refs"].as_array().unwrap();
            let timestamp = captured["timestamp_ms"].as_u64().unwrap();
            let at = second(timestamp);
            let rows = grid.axis(at).unwrap().rows().unwrap();
            assert_eq!(rows.len(), refs.len());
            assert_eq!(grid.timestamp_ms(at), Some(timestamp));
            for (row, expected) in rows.iter().zip(refs) {
                let symbol = expected["symbol"].as_str().unwrap();
                let spot = if kind == MatrixKind::Stocks {
                    format!("EQ:NSE:{symbol}")
                } else if symbol == "SENSEX" {
                    "IDX:BSE:SENSEX".to_string()
                } else {
                    format!("IDX:NSE:{symbol}")
                };
                assert_eq!(row.symbol, symbol);
                assert_eq!(row.spot, id(&registry, &spot));
                assert!(grid.present(row.spot, at));
                let futures = expected["futures"].as_array().unwrap();
                assert_eq!(row.futures.len(), futures.len());
                for ((expiry, sid), future) in row.futures.iter().zip(futures) {
                    let written_expiry = future["expiry"].as_str().unwrap();
                    let segment = if symbol == "SENSEX" { "BFO" } else { "NFO" };
                    assert_eq!(*expiry, parse_date(written_expiry).unwrap());
                    assert_eq!(
                        *sid,
                        id(
                            &registry,
                            &format!("FUT:{segment}:{symbol}:{written_expiry}")
                        )
                    );
                    assert!(grid.present(*sid, at));
                }
            }
        }
        if kind == MatrixKind::Stocks {
            assert_eq!(grid.ids(), &(269..=281).collect::<Vec<_>>());
            assert_eq!(grid.presence_bitmap(280), Some([0b0001_1100].as_slice()));
            assert_eq!(grid.presence_bitmap(281), Some([0b0001_1100].as_slice()));
            assert_eq!(grid.axis(OPEN).unwrap().rows().unwrap()[0].symbol, "M&M");
            assert_eq!(
                grid.axis(OPEN + 2).unwrap().rows().unwrap()[0].symbol,
                "ABB"
            );
            assert_eq!(
                grid.axis(OPEN + 5).unwrap().rows().unwrap()[0].symbol,
                "M&M"
            );
        }
    }
}

#[test]
fn one_sid_with_two_source_grids_keeps_both_original_frame_times() {
    let chain = chain("2026-10-29");
    let matrix = built(SourceGrid::matrix(
        &matrix_scan("matrix", MatrixKind::IndexFno),
        &registry(),
        LIMIT,
    ));
    assert_eq!(chain.timestamp_ms(OPEN), Some(1_793_245_500_500));
    assert_eq!(matrix.timestamp_ms(OPEN), Some(1_793_245_500_700));
    assert!(chain.present(1, OPEN));
    assert!(matrix.present(1, OPEN));
    assert_ne!(chain.source(), matrix.source());
    assert_eq!(chain.axis(OPEN).unwrap().rows(), None);
    assert_eq!(matrix.axis(OPEN).unwrap().strikes(), None);
}

fn registry_for(scan: &MatrixDayScan) -> Registry {
    let mut registry = Registry::default();
    let MatrixDerived::Batch(batch) = derive_matrix(scan, &registry).unwrap() else {
        panic!("fixture is classified")
    };
    registry.apply_batch(&batch).unwrap();
    registry
}

#[test]
fn a_refused_writer_frame_leaves_a_gap_and_keeps_the_archive_refusal_count() {
    let scan = matrix_scan("matrix_broken/vector_length", MatrixKind::Stocks);
    let grid = built(SourceGrid::matrix(&scan, &registry_for(&scan), LIMIT));
    let written = matrix_day("matrix_broken/vector_length", "STOCKS");
    assert_eq!(grid.refused_frames(), refused_count(written));
    for at in grid.bounds().unwrap().0..=grid.bounds().unwrap().1 {
        let captured = written["kept"]
            .as_array()
            .unwrap()
            .iter()
            .find(|frame| second(frame["timestamp_ms"].as_u64().unwrap()) == at);
        assert_eq!(
            grid.timestamp_ms(at),
            captured.map(|frame| frame["timestamp_ms"].as_u64().unwrap())
        );
        if captured.is_none() {
            assert_eq!(grid.axis(at), None);
            assert!(grid.ids().iter().all(|sid| !grid.present(*sid, at)));
        }
    }
}

#[test]
fn empty_sources_have_no_invented_bounds_timestamps_axes_or_securities() {
    let mut scan = matrix_scan("matrix", MatrixKind::Stocks);
    scan.kept.clear();
    let grid = built(SourceGrid::matrix(&scan, &registry_for(&scan), LIMIT));
    assert!(grid.is_empty());
    assert_eq!(grid.len(), 0);
    assert_eq!(grid.bounds(), None);
    assert_eq!(grid.timestamp_ms(OPEN), None);
    assert_eq!(grid.axis(OPEN), None);
    assert_eq!(grid.ids(), &[] as &[u32]);
    assert!(!grid.present(269, OPEN));
}

#[test]
fn a_source_refused_whole_is_not_replaced_by_a_grid_of_partial_frames() {
    let scan = matrix_scan("matrix_broken/zstd_truncated", MatrixKind::Stocks);
    assert_eq!(
        SourceGrid::matrix(&scan, &registry(), LIMIT)
            .unwrap_err()
            .kind(),
        "day"
    );
    let axes = scan_day_axes(&day_files(day(
        "broken/segments_disagree",
        "NIFTY",
        "2026-09-02",
    )));
    assert_eq!(
        SourceGrid::chain(&axes, &registry(), LIMIT)
            .unwrap_err()
            .kind(),
        "day"
    );
}

#[test]
fn a_stale_registered_sid_set_is_refused_instead_of_silently_dropping_ids() {
    let mut scan = matrix_scan("matrix", MatrixKind::Stocks);
    scan.kept.retain(|frame| frame.segment == 0);
    assert_eq!(
        SourceGrid::matrix(&scan, &registry(), LIMIT)
            .unwrap_err()
            .kind(),
        "identity"
    );
}
