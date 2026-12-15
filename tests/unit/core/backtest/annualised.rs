use super::conditions::{condition, decided};
use super::leg_risk::{DAY_1, Row, fills_of, ms};
use crate::backtest::days::annualised_on;
use crate::backtest::support::{Bench, example, fields};
use crate::calendar::market::sessions_before;
use crate::exchange::Exchange;
use crate::results::events::{EVENTS_FILE, Event};
use crate::results::fills::FillReason;
use crate::results::table::read_table;
use crate::tables::{DayKind, HolidayRow};
use serde_json::{Value, json};
use time::Date;
use time::macros::{date, time};

const VOL_IN_BAND: &str =
    "realised_vol(spot, 2, 1s) > 0.03468 and realised_vol(spot, 2, 1s) < 0.03475";
const OUTSIDE_THE_WINDOW: [Date; 2] = [date!(2025 - 02 - 26), date!(2026 - 12 - 25)];

fn nse(dates: &[Date]) -> Vec<HolidayRow> {
    dates
        .iter()
        .map(|date| HolidayRow {
            date: *date,
            exchange: Exchange::Nse,
            kind: DayKind::Holiday,
        })
        .collect()
}

fn run_over(holidays: &[Date]) -> (Vec<Row>, Vec<Event>) {
    let mut bench = Bench::examples();
    bench.holidays = nse(holidays);
    let document = condition(["09:20:00", "14:20:00"], VOL_IN_BAND, 1, &[], |_| {});
    let (folder, result) = bench.run(&document, fields(DAY_1, DAY_1));
    result.unwrap();
    let events = read_table(&folder.path().join(EVENTS_FILE)).unwrap();
    (fills_of(folder.path()), events)
}

fn unknown_annualisations(events: &[Event]) -> Vec<(i64, Date, Value)> {
    events
        .iter()
        .filter(|event| event.kind == "realised_vol_unknown")
        .map(|event| {
            let detail = serde_json::from_str(&event.detail).unwrap();
            (event.ts, event.date, detail)
        })
        .collect()
}

#[test]
fn a_day_s_annualisation_is_the_calendar_s_whatever_the_run_s_range() {
    let bench = Bench::examples();
    let document = example();
    let day = date!(2026 - 10 - 21);
    let holidays = nse(&[date!(2025 - 02 - 26), date!(2026 - 10 - 02)]);
    let catalogue = bench.catalogue(&fields(day, day));
    let folder = tempfile::tempdir().unwrap();
    let mut alone = bench.input(&document, fields(day, day), &catalogue, folder.path());
    alone.tables.holidays = &holidays;
    let wide = fields(date!(2026 - 10 - 19), date!(2026 - 10 - 28));
    let catalogue = bench.catalogue(&wide);
    let mut within = bench.input(&document, wide, &catalogue, folder.path());
    within.tables.holidays = &holidays;
    let expected = sessions_before(day, Exchange::Nse, &holidays);
    assert_eq!(expected, Ok(260.0));
    assert_eq!(annualised_on(&alone, &document, day), expected);
    assert_eq!(annualised_on(&within, &document, day), expected);
}

#[test]
fn a_run_s_realised_vol_is_annualised_by_the_260_sessions_before_its_day() {
    let (rows, events) = run_over(&OUTSIDE_THE_WINDOW);
    let decisions: Vec<i64> = decided(&rows, FillReason::Entry)
        .into_iter()
        .map(|row| row.0)
        .collect();
    let at = ms(time!(09:24:14));
    assert_eq!(decisions, [at, at], "{rows:?}");
    assert_eq!(unknown_annualisations(&events), []);
}

#[test]
fn a_year_without_holiday_rows_leaves_realised_vol_unknown_and_names_the_year() {
    let (rows, events) = run_over(&OUTSIDE_THE_WINDOW[1..]);
    assert_eq!(decided(&rows, FillReason::Entry), [], "{rows:?}");
    let cause = json!({ "cause": "no_holiday_rows", "exchange": "NSE", "years": [2025] });
    assert_eq!(
        unknown_annualisations(&events),
        [(ms(time!(09:15)), DAY_1, cause)]
    );
}
