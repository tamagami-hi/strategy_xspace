use super::support::{attribute, base_of, rates, row_on};
use crate::backtest::record::{ANALYSIS_DIR, BASE_VIEW, RUN_FILE};
use crate::backtest::support::{Bench, example, fields};
use crate::exchange::UnderlyingKind;
use crate::exposure::stored::{NO_KIND, StoredView, write_attribution};
use crate::results::view::VIEW_DIR;
use crate::results::view::ViewDay;
use std::fs;
use time::Date;
use time::macros::date;

const DAY_1: Date = date!(2026 - 10 - 26);
const DAY_2: Date = date!(2026 - 10 - 28);
const PCT: i64 = 12_345;

fn run() -> (Bench, tempfile::TempDir) {
    let bench = Bench::examples();
    let (folder, summary) = bench.run(&example(), fields(DAY_1, DAY_2));
    summary.unwrap();
    (bench, folder)
}

fn removed(day: &mut ViewDay) {
    day.kept = false;
    day.removed_by = Some("dte".to_string());
    day.day.gross_pnl = Some(0);
}

#[test]
fn a_removed_day_has_no_row_and_a_kept_day_equals_the_base_view_s() {
    let (bench, folder) = run();
    let base = base_of(folder.path());
    let whole = attribute(&bench.archive, &base, &rates());
    let mut view = base.clone();
    removed(&mut view.days[0]);
    let read = attribute(&bench.archive, &view, &rates());
    assert_eq!(read.opened, [DAY_2]);
    assert_eq!(read.attributed.rows.len(), 1);
    assert_eq!(read.attributed.rows[0], *row_on(&whole.attributed, DAY_2));
    assert!(read.attributed.book.iter().all(|row| row.date == DAY_2));
}

#[test]
fn a_percentage_moves_the_net_alone_and_no_part_or_greek() {
    let (bench, folder) = run();
    let base = base_of(folder.path());
    let whole = attribute(&bench.archive, &base, &rates());
    let mut view = base.clone();
    for day in &mut view.days {
        day.pct_slippage = Some(PCT);
        day.day.net_pnl = day.day.net_pnl.map(|net| net - PCT);
    }
    let read = attribute(&bench.archive, &view, &rates());
    assert_eq!(read.attributed.book, whole.attributed.book);
    for (moved, row) in read.attributed.rows.iter().zip(&whole.attributed.rows) {
        assert_eq!(moved.pct_slippage, Some(PCT));
        assert_eq!(moved.net_pnl, row.net_pnl.map(|net| net - PCT));
        assert_eq!(moved.residual, row.residual);
        assert_eq!((moved.delta, moved.vega), (row.delta, row.vega));
    }
}

#[test]
fn a_row_is_the_same_with_every_later_day_gone() {
    let (bench, folder) = run();
    let base = base_of(folder.path());
    let whole = attribute(&bench.archive, &base, &rates());
    let mut shorter = base.clone();
    shorter.days.truncate(1);
    shorter.trades.retain(|trade| trade.entry_date == DAY_1);
    let read = attribute(&bench.archive, &shorter, &rates());
    assert_eq!(read.attributed.rows[0], *row_on(&whole.attributed, DAY_1));
}

#[test]
fn the_same_view_writes_the_same_files_byte_for_byte() {
    let (bench, folder) = run();
    let stored = base_of(folder.path());
    let [first, second] = [(), ()].map(|()| {
        let out = tempfile::tempdir().unwrap();
        let read = attribute(&bench.archive, &stored, &rates());
        write_attribution(out.path(), &read.attributed).unwrap();
        out
    });
    for name in ["attribution.parquet", "book.parquet", "attribution.json"] {
        let bytes = |folder: &tempfile::TempDir| fs::read(folder.path().join(name)).unwrap();
        assert_eq!(bytes(&first), bytes(&second), "{name}");
    }
}

#[test]
fn a_stored_view_takes_its_trades_kind_from_the_run_s_document_and_names_a_missing_one() {
    let (_, folder) = run();
    assert_eq!(base_of(folder.path()).kind, UnderlyingKind::Index);
    let run_file = folder.path().join(RUN_FILE);
    let mut record: serde_json::Value =
        serde_json::from_slice(&fs::read(&run_file).unwrap()).unwrap();
    record["document"]["underlying"] = serde_json::json!({ "name": "NIFTY" });
    fs::write(&run_file, serde_json::to_vec(&record).unwrap()).unwrap();
    let view = folder
        .path()
        .join(ANALYSIS_DIR)
        .join(BASE_VIEW)
        .join(VIEW_DIR);
    let refused = StoredView::read(folder.path(), &view).unwrap_err();
    assert_eq!(refused.to_string(), NO_KIND);
}
