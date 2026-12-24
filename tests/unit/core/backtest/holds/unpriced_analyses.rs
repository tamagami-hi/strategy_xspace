use super::unpriced_support::*;
use crate::backtest::support::{Bench, fields};
use crate::exposure::rows::AttributionRow;
use crate::exposure::support::{attribute, base_of, rates};
use crate::margin::stored::read_view;
use tempfile::TempDir;
use time::Date;

fn stored_run(bench: &Bench, from: Date) -> TempDir {
    let document = overnight("09:20:00", "09:16:00", |_| {});
    let (folder, summary) = bench.run(&document, fields(from, DAYS[3]));
    summary.unwrap();
    folder
}

fn bench() -> Bench {
    bench_of(&DAYS[..4], |day, _| Priced {
        call: (day != DAYS[1]).then_some(LTP),
        ..QUIET
    })
}

fn on(rows: &[AttributionRow], day: Date) -> &AttributionRow {
    rows.iter().find(|row| row.date == day).unwrap()
}

#[test]
fn the_days_after_a_lost_one_are_attributed_as_a_run_that_starts_there_attributes_them() {
    let bench = bench();
    let whole = stored_run(&bench, DAYS[0]);
    let after = stored_run(&bench, DAYS[2]);
    let read = |folder: &TempDir| attribute(&bench.archive, &base_of(folder.path()), &rates());
    let (whole, after) = (read(&whole).attributed.rows, read(&after).attributed.rows);
    let dates: Vec<Date> = whole.iter().map(|row| row.date).collect();
    assert_eq!(dates, [DAYS[0], DAYS[2], DAYS[3]]);
    assert_eq!(on(&whole, DAYS[0]).unknown, None);
    assert_eq!(on(&whole, DAYS[2]), on(&after, DAYS[2]));
    assert_eq!(on(&whole, DAYS[2]).unknown, None);
    assert!(on(&whole, DAYS[2]).delta.is_some());
}

#[test]
fn the_margin_reads_the_position_a_view_left_out_for_the_kept_days_it_was_held() {
    let bench = bench();
    let folder = stored_run(&bench, DAYS[0]);
    let view = folder.path().join("analysis/base/view");
    let read = read_view(folder.path(), &view).unwrap();
    let entered: Vec<Date> = read.trades.iter().map(|trade| trade.entry_date).collect();
    assert_eq!(entered.len(), 3);
    assert!(entered.contains(&DAYS[0]));
    let kept = stored_run(&bench, DAYS[2]);
    let view = kept.path().join("analysis/base/view");
    assert_eq!(read_view(kept.path(), &view).unwrap().trades.len(), 2);
}
