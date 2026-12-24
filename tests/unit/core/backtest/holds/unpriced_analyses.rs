use super::unpriced_support::*;
use crate::backtest::support::{Bench, fields};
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

#[test]
fn attribution_reads_a_spoiled_run_as_a_run_that_starts_after_it() {
    let bench = bench();
    let read = |from: Date| {
        let folder = stored_run(&bench, from);
        attribute(&bench.archive, &base_of(folder.path()), &rates())
            .attributed
            .rows
    };
    let (whole, after) = (read(DAYS[0]), read(DAYS[2]));
    let dates: Vec<Date> = whole.iter().map(|row| row.date).collect();
    assert_eq!(dates, DAYS[2..4]);
    assert_eq!(whole, after);
    assert_eq!(whole[0].unknown, None);
    assert!(whole[0].delta.is_some());
}

#[test]
fn margin_reads_only_the_kept_cycles_positions() {
    let bench = bench();
    let folder = stored_run(&bench, DAYS[0]);
    let view = folder.path().join("analysis/base/view");
    let read = read_view(folder.path(), &view).unwrap();
    let entered: Vec<Date> = read.trades.iter().map(|trade| trade.entry_date).collect();
    assert_eq!(entered, DAYS[2..4]);
}
