use super::{HolidaysMissing, session_day, session_dte};
use crate::exchange::Exchange;
use crate::tables::{DayKind, HolidayRow};
use time::Date;
use time::macros::date;

const NSE: Exchange = Exchange::Nse;
const MONDAY_EXPIRY: Date = date!(2026 - 12 - 14);

fn holiday(date: Date, exchange: Exchange) -> HolidayRow {
    HolidayRow {
        date,
        exchange,
        kind: DayKind::Holiday,
    }
}

fn budget_2025(saturday: bool) -> Vec<HolidayRow> {
    let mut rows = vec![holiday(date!(2025 - 02 - 26), NSE)];
    if saturday {
        rows.push(HolidayRow {
            date: date!(2025 - 02 - 01),
            exchange: NSE,
            kind: DayKind::FullSession,
        });
    }
    rows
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

#[test]
fn the_day_a_session_dte_names_steps_back_over_holidays_and_weekends() {
    let holidays = tuesday_off();
    let day = |sessions| session_day(MONDAY_EXPIRY, sessions, NSE, &holidays);
    assert_eq!(day(0), Some(MONDAY_EXPIRY));
    assert_eq!(day(1), Some(date!(2026 - 12 - 11)));
    assert_eq!(day(2), Some(date!(2026 - 12 - 10)));
    let friday_off = [holiday(date!(2026 - 12 - 11), NSE)];
    let over = session_day(MONDAY_EXPIRY, 1, NSE, &friday_off);
    assert_eq!(over, Some(date!(2026 - 12 - 10)));
}

#[test]
fn the_day_a_session_dte_names_is_unknown_past_a_year_with_no_holiday_rows() {
    let holidays = [holiday(date!(2027 - 01 - 26), NSE)];
    let expiry = date!(2027 - 01 - 05);
    assert_eq!(
        session_day(expiry, 2, NSE, &holidays),
        Some(date!(2027 - 01 - 01))
    );
    assert_eq!(session_day(expiry, 4, NSE, &holidays), None);
    assert_eq!(session_day(MONDAY_EXPIRY, 1, NSE, &[]), None);
}

#[test]
fn a_full_saturday_session_counts_as_a_session() {
    let expiry = date!(2025 - 02 - 06);
    let friday = date!(2025 - 01 - 31);
    assert_eq!(session_dte(expiry, friday, NSE, &budget_2025(true)), Ok(5));
    assert_eq!(session_dte(expiry, friday, NSE, &budget_2025(false)), Ok(4));
    let saturday = date!(2025 - 02 - 01);
    assert_eq!(
        session_dte(expiry, saturday, NSE, &budget_2025(true)),
        Ok(4)
    );
    assert_eq!(
        session_day(expiry, 4, NSE, &budget_2025(true)),
        Some(saturday)
    );
    assert_eq!(
        session_day(expiry, 4, NSE, &budget_2025(false)),
        Some(friday)
    );
}

#[test]
fn a_weekend_with_only_a_special_session_counts_no_session() {
    let holidays = [holiday(date!(2023 - 11 - 14), NSE)];
    let expiry = date!(2023 - 11 - 16);
    let muhurat_friday = date!(2023 - 11 - 10);
    assert_eq!(session_dte(expiry, muhurat_friday, NSE, &holidays), Ok(3));
}

#[test]
fn another_exchange_s_full_session_counts_nothing() {
    let mut holidays = budget_2025(false);
    holidays.push(HolidayRow {
        date: date!(2025 - 02 - 01),
        exchange: Exchange::Bse,
        kind: DayKind::FullSession,
    });
    let friday = date!(2025 - 01 - 31);
    assert_eq!(
        session_dte(date!(2025 - 02 - 06), friday, NSE, &holidays),
        Ok(4)
    );
}

#[test]
fn a_year_with_only_a_full_session_row_is_still_unknown() {
    let rows = [HolidayRow {
        date: date!(2025 - 02 - 01),
        exchange: NSE,
        kind: DayKind::FullSession,
    }];
    let missing = session_dte(date!(2025 - 02 - 06), date!(2025 - 01 - 31), NSE, &rows);
    assert_eq!(
        missing,
        Err(HolidaysMissing {
            exchange: NSE,
            years: vec![2025],
        })
    );
}
