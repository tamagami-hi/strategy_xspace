use crate::backtest::days::annualised_on;
use crate::backtest::support::{Bench, example, fields};
use crate::calendar::market::sessions_before;
use crate::exchange::Exchange;
use crate::tables::HolidayRow;
use time::macros::date;

#[test]
fn a_day_s_annualisation_is_the_calendar_s_whatever_the_run_s_range() {
    let bench = Bench::examples();
    let document = example();
    let day = date!(2026 - 10 - 21);
    let holidays = [HolidayRow {
        date: date!(2026 - 10 - 02),
        exchange: Exchange::Nse,
    }];
    let catalogue = bench.catalogue(&fields(day, day));
    let folder = tempfile::tempdir().unwrap();
    let mut alone = bench.input(&document, fields(day, day), &catalogue, folder.path());
    alone.tables.holidays = &holidays;
    let wide = fields(date!(2026 - 10 - 19), date!(2026 - 10 - 28));
    let catalogue = bench.catalogue(&wide);
    let mut within = bench.input(&document, wide, &catalogue, folder.path());
    within.tables.holidays = &holidays;
    let expected = sessions_before(day, Exchange::Nse, &holidays);
    assert_eq!(annualised_on(&alone, &document, day), expected);
    assert_eq!(annualised_on(&within, &document, day), expected);
    assert!(expected.is_some_and(|sessions| (240.0..262.0).contains(&sessions)));
}
