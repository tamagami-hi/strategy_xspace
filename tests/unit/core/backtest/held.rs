use crate::archive::chain::day::DayColumns;
use crate::archive::layout::Underlying;
use crate::backtest::input::HeldDay;
use crate::backtest::support::{Bench, example, fields};
use crate::spec::series::{column_of, columns};
use time::Date;
use time::macros::date;

const DAYS: [Date; 7] = [
    date!(2026 - 10 - 19),
    date!(2026 - 10 - 20),
    date!(2026 - 10 - 21),
    date!(2026 - 10 - 22),
    date!(2026 - 10 - 23),
    date!(2026 - 10 - 26),
    date!(2026 - 10 - 28),
];

#[test]
fn a_run_names_the_largest_day_it_held_as_an_open_of_its_own_measures_it() {
    let bench = Bench::examples();
    let document = example();
    let (_folder, summary) = bench.run(&document, fields(DAYS[0], DAYS[6]));
    let summary = summary.unwrap();
    let nifty = Underlying::from_name("NIFTY").unwrap();
    let wanted: Vec<_> = columns(&document).into_iter().map(column_of).collect();
    let mut largest: Option<HeldDay> = None;
    for date in DAYS {
        let bytes = DayColumns::open(&bench.archive, nifty, date, &wanted)
            .unwrap()
            .heap_bytes();
        if largest.is_none_or(|found| bytes > found.bytes) {
            largest = Some(HeldDay { date, bytes });
        }
    }
    assert!(largest.is_some_and(|found| found.bytes > 0));
    assert_eq!(summary.largest_day, largest);
}
