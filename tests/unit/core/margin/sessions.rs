use super::{previous_session, sessions_to};
use crate::exchange::Exchange;
use crate::tables::{DayKind, HolidayRow};
use time::Date;
use time::macros::date;

const NSE: Exchange = Exchange::Nse;

fn holiday(date: Date) -> HolidayRow {
    HolidayRow {
        date,
        exchange: NSE,
        kind: DayKind::Holiday,
    }
}

#[test]
fn the_session_before_a_monday_is_the_friday_its_files_are_held_for() {
    let friday = date!(2026 - 11 - 06);
    let held = |date| date == friday;
    let before = previous_session(date!(2026 - 11 - 09), NSE, &[], held);
    assert_eq!(before, Some(friday));
}

#[test]
fn a_special_sunday_session_s_files_are_the_session_before_monday() {
    let held = [date!(2026 - 11 - 06), date!(2026 - 11 - 08)];
    let before = previous_session(date!(2026 - 11 - 09), NSE, &[], |date| held.contains(&date));
    assert_eq!(before, Some(date!(2026 - 11 - 08)));
}

#[test]
fn a_holiday_is_passed_over_and_a_trading_day_with_no_files_never_is() {
    let monday = date!(2026 - 10 - 19);
    let held = |date| date == monday;
    let (tuesday, wednesday) = (date!(2026 - 10 - 20), date!(2026 - 10 - 21));
    let holidays = [holiday(tuesday)];
    let before = previous_session(wednesday, NSE, &holidays, held);
    assert_eq!(before, Some(monday));
    assert_eq!(previous_session(wednesday, NSE, &[], held), None);
}

#[test]
fn the_sessions_to_an_expiry_count_trading_days_after_the_day_up_to_it() {
    let expiry = date!(2026 - 11 - 23);
    let to = |date| sessions_to(expiry, date, NSE, &[]);
    assert_eq!(to(expiry), 0);
    assert_eq!(to(date!(2026 - 11 - 20)), 1);
    assert_eq!(to(date!(2026 - 11 - 17)), 4);
    assert_eq!(to(date!(2026 - 11 - 16)), 5);
    let holidays = [holiday(date!(2026 - 11 - 18))];
    let on = date!(2026 - 11 - 16);
    assert_eq!(sessions_to(expiry, on, NSE, &holidays), 4);
}
