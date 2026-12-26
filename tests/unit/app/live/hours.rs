use super::*;
use ssp_core::tables::DayKind;
use time::macros::{date, datetime};

pub(crate) const MONDAY: Date = date!(2026 - 12 - 28);

fn session(exchange: Exchange, close: Time) -> SessionRow {
    SessionRow {
        id: 1,
        exchange,
        segment: Segment::Fo,
        open: time!(09:15),
        close,
        expiring_index_close: None,
        effective_from: date!(2026 - 12 - 07),
        verified: false,
        on_date: None,
    }
}

fn row(date: Date, kind: DayKind) -> HolidayRow {
    HolidayRow {
        date,
        exchange: Exchange::Nse,
        kind,
    }
}

fn nse(now: OffsetDateTime, sessions: &[SessionRow], holidays: &[HolidayRow]) -> Today {
    today(now, sessions, holidays, &[Exchange::Nse])
}

pub(crate) fn monday() -> Hours {
    let sessions = [session(Exchange::Nse, time!(15:45))];
    match nse(datetime!(2026-12-28 07:00 +05:30), &sessions, &[]) {
        Today::Session(hours) => hours,
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_weekday_has_its_token_at_8_32_07_and_its_line_five_minutes_before_the_open() {
    let hours = monday();
    assert_eq!(hours.date, MONDAY);
    assert_eq!(hours.token_from(), datetime!(2026-12-28 08:32:07 +05:30));
    assert_eq!(hours.line_from(), datetime!(2026-12-28 09:10 +05:30));
    assert_eq!(hours.list_missed_at(), datetime!(2026-12-28 09:14 +05:30));
    assert_eq!(hours.open, datetime!(2026-12-28 09:15 +05:30));
    assert_eq!(hours.close, datetime!(2026-12-28 15:45 +05:30));
}

#[test]
fn a_holiday_a_saturday_and_a_sunday_have_no_session() {
    let sessions = [session(Exchange::Nse, time!(15:45))];
    let holiday = [row(MONDAY, DayKind::Holiday)];
    let on_monday = nse(datetime!(2026-12-28 09:00 +05:30), &sessions, &holiday);
    assert_eq!(on_monday, Today::NoSession(MONDAY));
    for day in [date!(2026 - 12 - 26), date!(2026 - 12 - 27)] {
        let now = at_ist(day, time!(09:00));
        assert_eq!(nse(now, &sessions, &[]), Today::NoSession(day));
    }
}

#[test]
fn a_weekend_day_with_a_session_row_is_a_day_like_any_other() {
    let sunday = date!(2026 - 12 - 27);
    let sessions = [session(Exchange::Nse, time!(15:45))];
    let full = [row(sunday, DayKind::FullSession)];
    let now = at_ist(sunday, time!(08:00));
    assert!(matches!(nse(now, &sessions, &full), Today::Session(_)));
    let special = SessionRow {
        open: time!(18:00),
        close: time!(19:15),
        on_date: Some(sunday),
        ..session(Exchange::Nse, time!(15:45))
    };
    let Today::Session(hours) = nse(now, &[special], &[]) else {
        panic!("a special session is a session");
    };
    assert_eq!(hours.line_from(), datetime!(2026-12-27 17:55 +05:30));
}

#[test]
fn two_exchanges_give_the_widest_hours_and_a_day_without_a_row_is_unknown() {
    let now = datetime!(2026-12-28 07:00 +05:30);
    let sessions = [
        session(Exchange::Nse, time!(15:40)),
        session(Exchange::Bse, time!(15:45)),
    ];
    let Today::Session(both) = today(now, &sessions, &[], &Exchange::ALL) else {
        panic!("a weekday holds a session");
    };
    assert_eq!(both.close, datetime!(2026-12-28 15:45 +05:30));
    let unknown = today(now, &sessions[..1], &[], &Exchange::ALL);
    assert_eq!(unknown, Today::HoursUnknown(MONDAY));
}

#[test]
fn the_session_holds_its_first_and_its_last_second() {
    let hours = monday();
    assert!(hours.hold(hours.open) && hours.hold(hours.close));
    assert!(!hours.hold(hours.open - Duration::seconds(1)));
    assert!(!hours.hold(hours.close + Duration::seconds(1)));
}
