use super::{HolidaysMissing, session_dte};
use crate::exchange::Exchange;
use crate::tables::HolidayRow;
use time::Date;
use time::macros::date;

const NSE: Exchange = Exchange::Nse;
const MONDAY_EXPIRY: Date = date!(2026 - 12 - 14);

fn holiday(date: Date, exchange: Exchange) -> HolidayRow {
    HolidayRow { date, exchange }
}

fn tuesday_off() -> Vec<HolidayRow> {
    vec![holiday(date!(2026 - 12 - 15), NSE)]
}

#[test]
fn a_tuesday_expiry_moved_to_monday_is_session_dte_0_on_monday_and_1_on_friday() {
    let holidays = tuesday_off();
    let on = |date| session_dte(MONDAY_EXPIRY, date, NSE, &holidays);
    assert_eq!(on(MONDAY_EXPIRY), Ok(0));
    assert_eq!(on(date!(2026 - 12 - 11)), Ok(1));
    assert_eq!(on(date!(2026 - 12 - 10)), Ok(2));
}

#[test]
fn a_holiday_before_the_expiry_is_no_session() {
    let holidays = [holiday(date!(2026 - 12 - 11), NSE)];
    let thursday = date!(2026 - 12 - 10);
    assert_eq!(session_dte(MONDAY_EXPIRY, thursday, NSE, &holidays), Ok(1));
}

#[test]
fn a_year_the_holiday_table_does_not_cover_is_unknown_and_named() {
    let holidays = tuesday_off();
    let expiry = date!(2027 - 01 - 05);
    let missing = session_dte(expiry, date!(2026 - 12 - 31), NSE, &holidays);
    assert_eq!(
        missing,
        Err(HolidaysMissing {
            exchange: NSE,
            years: vec![2027],
        })
    );
}

#[test]
fn another_exchange_s_holidays_cover_nothing() {
    let holidays = [holiday(date!(2026 - 12 - 15), Exchange::Bse)];
    let friday = date!(2026 - 12 - 11);
    let missing = session_dte(MONDAY_EXPIRY, friday, NSE, &holidays);
    assert_eq!(
        missing,
        Err(HolidaysMissing {
            exchange: NSE,
            years: vec![2026],
        })
    );
}

#[test]
fn the_expiry_day_itself_needs_no_holiday_row() {
    assert_eq!(session_dte(MONDAY_EXPIRY, MONDAY_EXPIRY, NSE, &[]), Ok(0));
}
