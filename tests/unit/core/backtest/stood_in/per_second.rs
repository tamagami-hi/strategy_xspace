use super::support::*;
use crate::backtest::support::{Bench, example, fields};
use tempfile::TempDir;
use time::Date;
use time::macros::date;

const FROM: Date = date!(2026 - 10 - 26);
const TO: Date = date!(2026 - 10 - 30);
const DECEMBER: Date = date!(2026 - 12 - 01);

fn bench(date: Date) -> Bench {
    let mut bench = Bench::examples();
    bench.charges = charges_from(&bench.charges, date);
    bench.lot_sizes = lots_from(&bench.lot_sizes, "NIFTY", date);
    bench
}

fn ran(bench: &Bench) -> (TempDir, Vec<String>) {
    let (folder, summary) = bench.run(&example(), fields(FROM, TO));
    (folder, summary.unwrap().metrics.labels)
}

#[test]
fn a_per_second_run_on_stand_ins_is_the_run_on_its_own_rows_but_for_their_names() {
    let (own, plain) = ran(&bench(date!(2018 - 01 - 01)));
    let (folder, labels) = ran(&bench(DECEMBER));
    assert!(!fills(folder.path()).is_empty());
    assert_eq!(stood(&plain), Vec::<&str>::new());
    let named = stood(&labels);
    assert_eq!(named.len(), 2, "{named:?}");
    assert!(named[0].starts_with(
        "Stand-in lot size: NIFTY options 65, really from the contract expiring 2026-12-01, used for "
    ));
    assert!(named[1].contains(
        "NIFTY, NSE index options, really from 2026-12-01, used for the days 2026-10-26 to "
    ));
    same_but_for_the_naming(own.path(), folder.path());
}
