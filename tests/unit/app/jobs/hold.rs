use super::*;
use ssp_core::tables::DayKind;
use time::macros::{date, datetime, time};

fn session(id: i64, exchange: Exchange, close: Time, from: Date) -> SessionRow {
    SessionRow {
        id,
        exchange,
        segment: Segment::Fo,
        open: time!(09:15),
        close,
        expiring_index_close: None,
        effective_from: from,
        verified: false,
        on_date: None,
    }
}

fn both() -> Vec<SessionRow> {
    vec![
        session(1, Exchange::Nse, time!(15:40), date!(2026 - 08 - 03)),
        session(2, Exchange::Bse, time!(15:40), date!(2026 - 08 - 03)),
    ]
}

fn holiday(exchange: Exchange) -> HolidayRow {
    HolidayRow {
        date: date!(2026 - 10 - 30),
        exchange,
        kind: DayKind::Holiday,
    }
}

#[test]
fn with_the_hold_on_inside_the_session_work_is_held_until_the_close_in_force() {
    let hold = hold_at(datetime!(2026-10-30 10:00 +05:30), true, &both(), &[]);
    assert!(hold.holds_work());
    assert!(hold.hours.trading_day);
    assert_eq!(hold.held_until, Some(datetime!(2026-10-30 15:40 +05:30)));
    assert_eq!(hold.opens, Some(datetime!(2026-10-30 09:15 +05:30)));
    assert_eq!(hold.closes, Some(datetime!(2026-10-30 15:40 +05:30)));
    assert_eq!(
        hold.closed_after_session(datetime!(2026-10-30 10:00 +05:30)),
        None
    );
}

#[test]
fn at_the_close_the_hold_ends_and_the_day_counts_as_closed_after_its_session() {
    let close = datetime!(2026-10-30 15:40 +05:30);
    let hold = hold_at(close, true, &both(), &[]);
    assert!(!hold.holds_work());
    assert_eq!(hold.held_until, None);
    assert_eq!(
        hold.closed_after_session(close),
        Some(date!(2026 - 10 - 30))
    );
    let morning = datetime!(2026-10-30 09:14:59 +05:30);
    let before = hold_at(morning, true, &both(), &[]);
    assert!(!before.holds_work());
    assert_eq!(before.closed_after_session(morning), None);
}

#[test]
fn a_weekend_has_no_session_and_no_close() {
    let saturday = datetime!(2026-10-31 11:00 +05:30);
    let hold = hold_at(saturday, true, &both(), &[]);
    assert!(!hold.holds_work());
    assert!(!hold.hours.trading_day);
    assert_eq!((hold.opens, hold.closes), (None, None));
    assert_eq!(hold.closed_after_session(saturday), None);
}

#[test]
fn a_holiday_on_one_exchange_still_holds_and_on_both_releases() {
    let at = datetime!(2026-10-30 10:00 +05:30);
    let one = hold_at(at, true, &both(), &[holiday(Exchange::Nse)]);
    assert!(one.holds_work());
    let all = hold_at(
        at,
        true,
        &both(),
        &[holiday(Exchange::Nse), holiday(Exchange::Bse)],
    );
    assert!(!all.holds_work());
    assert!(!all.hours.trading_day);
    assert_eq!(all.closes, None);
}

#[test]
fn a_trading_day_without_an_fo_row_holds_all_day_with_no_known_end() {
    let only_nse = vec![session(
        1,
        Exchange::Nse,
        time!(15:40),
        date!(2026 - 08 - 03),
    )];
    let evening = datetime!(2026-10-30 20:00 +05:30);
    let hold = hold_at(evening, true, &only_nse, &[]);
    assert!(hold.holds_work());
    assert_eq!(hold.held_until, None);
    assert_eq!(hold.closed_after_session(evening), None);
}

#[test]
fn a_later_close_on_one_exchange_is_the_days_close() {
    let rows = vec![
        session(1, Exchange::Nse, time!(15:30), date!(2026 - 08 - 03)),
        session(2, Exchange::Bse, time!(15:45), date!(2026 - 08 - 03)),
    ];
    let hold = hold_at(datetime!(2026-10-30 15:35 +05:30), true, &rows, &[]);
    assert!(hold.holds_work());
    assert_eq!(hold.held_until, Some(datetime!(2026-10-30 15:45 +05:30)));
    assert_eq!(hold.closes, Some(datetime!(2026-10-30 15:45 +05:30)));
}

#[test]
fn with_the_hold_off_the_session_is_open_but_holds_no_work() {
    let at = datetime!(2026-10-30 10:00 +05:30);
    let hold = hold_at(at, false, &both(), &[]);
    assert!(hold.session_open());
    assert!(!hold.holds_work());
    assert_eq!(hold.starts_after(), None);
    assert_eq!(hold.held_until, Some(datetime!(2026-10-30 15:40 +05:30)));
    assert_eq!(hold.closed_after_session(at), None);
    let close = datetime!(2026-10-30 15:40 +05:30);
    let closed = hold_at(close, false, &both(), &[]);
    assert_eq!(
        closed.closed_after_session(close),
        Some(date!(2026 - 10 - 30))
    );
    let only_nse = vec![session(
        1,
        Exchange::Nse,
        time!(15:40),
        date!(2026 - 08 - 03),
    )];
    let unknown = hold_at(datetime!(2026-10-30 20:00 +05:30), false, &only_nse, &[]);
    assert!(unknown.session_open());
    assert!(!unknown.holds_work());
}

#[test]
fn with_the_hold_on_queued_work_starts_after_the_close_in_force() {
    let hold = hold_at(datetime!(2026-10-30 10:00 +05:30), true, &both(), &[]);
    assert_eq!(
        hold.starts_after(),
        Some(datetime!(2026-10-30 15:40 +05:30))
    );
    let saturday = hold_at(datetime!(2026-10-31 11:00 +05:30), true, &both(), &[]);
    assert_eq!(saturday.starts_after(), None);
}

#[test]
fn a_special_session_on_a_sunday_holds_work_and_names_its_own_open_and_close() {
    let sunday = date!(2026 - 11 - 08);
    let muhurat = SessionRow {
        id: 3,
        open: time!(18:00),
        on_date: Some(sunday),
        ..session(3, Exchange::Nse, time!(19:15), sunday)
    };
    let rows = [both(), vec![muhurat]].concat();
    let hold = hold_at(datetime!(2026-11-08 18:30 +05:30), true, &rows, &[]);
    assert!(hold.holds_work());
    assert_eq!(hold.held_until, Some(datetime!(2026-11-08 19:15 +05:30)));
    assert_eq!(
        (hold.opens, hold.closes),
        (
            Some(datetime!(2026-11-08 18:00 +05:30)),
            Some(datetime!(2026-11-08 19:15 +05:30))
        )
    );
}
