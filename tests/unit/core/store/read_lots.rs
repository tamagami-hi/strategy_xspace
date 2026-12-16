use super::*;
use time::macros::date;

#[test]
fn a_stored_matrix_day_gives_each_legs_lot_as_its_archive_day_does() {
    let archive = copied(&[
        ("archive", "INDICES/NIFTY/2026-10-29.bin.zst"),
        ("matrix", "INDICES_FnO/2026-10-29.bin.zst"),
        ("matrix", "STOCKS/2026-10-29.bin.zst"),
        ("matrix", "STOCKS/2026-10-29.p2.bin.zst"),
    ]);
    let (cache, date) = (tempfile::tempdir().unwrap(), date!(2026 - 10 - 29));
    built(
        cache.path(),
        archive.path(),
        date,
        Orientation::SecurityMajor,
    );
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
        let day = source
            .plan_matrix(&symbols, &WIRE_ORDER)
            .unwrap()
            .build()
            .unwrap();
        let files = matrix_files_of_day(archive.path(), kind, date).unwrap();
        let expected = plan_matrix_day(files, &symbols, &WIRE_ORDER)
            .unwrap()
            .build()
            .unwrap();
        let mut known = 0;
        for frame in 0..expected.len() {
            for (row, symbol) in symbols.iter().enumerate() {
                for leg in Leg::ALL {
                    let lot = expected.lot_size(frame, row, leg);
                    assert_eq!(day.lot_size(frame, row, leg), lot, "{symbol} {leg:?}");
                    known += usize::from(lot.is_some());
                }
            }
        }
        assert!(known > 0, "{kind:?}");
    }
}
