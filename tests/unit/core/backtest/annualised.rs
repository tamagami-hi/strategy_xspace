use super::conditions::{condition, decided};
use super::leg_risk::{ms, run};
use crate::backtest::days::annualised_on;
use crate::backtest::support::{Bench, example, fields};
use crate::calendar::market::sessions_before;
use crate::exchange::Exchange;
use crate::results::fills::FillReason;
use crate::tables::HolidayRow;
use time::macros::{date, time};

const VOL_IN_BAND: &str =
    "realised_vol(spot, 2, 1s) > 0.03468 and realised_vol(spot, 2, 1s) < 0.03475";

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
    assert_eq!(expected, Some(260.0));
    assert_eq!(annualised_on(&alone, &document, day), expected);
    assert_eq!(annualised_on(&within, &document, day), expected);
}

#[test]
fn a_run_s_realised_vol_is_annualised_by_the_260_sessions_before_its_day() {
    let document = condition(["09:20:00", "14:20:00"], VOL_IN_BAND, 1, &[], |_| {});
    let rows = run(&document);
    let decisions: Vec<i64> = decided(&rows, FillReason::Entry)
        .into_iter()
        .map(|row| row.0)
        .collect();
    let at = ms(time!(09:24:14));
    assert_eq!(decisions, [at, at], "{rows:?}");
}
